//! Minimal HTTP/1.1 GET over an already-open stream (Tor stream, optionally wrapped in TLS).
//! Small on purpose: one request per connection, `Connection: close`, bounded sizes,
//! Content-Length or chunked bodies. No cookies, no redirects, no identifying headers.

use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

use crate::Error;

const MAX_HEADER_BYTES: usize = 32 * 1024;

#[derive(Debug)]
pub struct Response {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Response {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }
}

pub async fn get_over<S: AsyncRead + AsyncWrite + Unpin>(
    mut stream: S,
    host_header: &str,
    path: &str,
    max_body: usize,
) -> Result<Response, Error> {
    if host_header.contains(['\r', '\n']) || path.contains(['\r', '\n', ' ']) {
        return Err(Error::Http("invalid request target".into()));
    }
    // A generic User-Agent and nothing else that could identify the device or the user.
    let req = format!(
        "GET {path} HTTP/1.1\r\nHost: {host_header}\r\nUser-Agent: Mozilla/5.0\r\nAccept: application/json\r\nConnection: close\r\n\r\n"
    );
    stream.write_all(req.as_bytes()).await.map_err(|e| Error::Http(e.to_string()))?;
    stream.flush().await.map_err(|e| Error::Http(e.to_string()))?;

    let limit = MAX_HEADER_BYTES + max_body + 16 * 1024; // chunk-size lines etc.
    let mut buf = Vec::new();
    let mut chunk = [0u8; 16 * 1024];
    loop {
        match stream.read(&mut chunk).await {
            Ok(0) => break,
            Ok(n) => {
                buf.extend_from_slice(&chunk[..n]);
                if buf.len() > limit {
                    return Err(Error::Http("response too large".into()));
                }
            }
            // Many servers close TLS without close_notify; what we have may still be complete.
            Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof && !buf.is_empty() => break,
            Err(e) => return Err(Error::Http(e.to_string())),
        }
    }
    parse(&buf, max_body)
}

pub fn parse(raw: &[u8], max_body: usize) -> Result<Response, Error> {
    let bad = |m: &str| Error::Http(m.to_string());
    let end = raw.windows(4).position(|w| w == b"\r\n\r\n").ok_or_else(|| bad("incomplete headers"))?;
    if end > MAX_HEADER_BYTES {
        return Err(bad("headers too large"));
    }
    let head = std::str::from_utf8(&raw[..end]).map_err(|_| bad("non-UTF-8 headers"))?;
    let mut lines = head.split("\r\n");
    let status_line = lines.next().unwrap_or_default();
    let mut parts = status_line.splitn(3, ' ');
    if !parts.next().unwrap_or_default().starts_with("HTTP/1.") {
        return Err(bad("not HTTP/1.x"));
    }
    let status: u16 = parts.next().and_then(|s| s.parse().ok()).ok_or_else(|| bad("bad status"))?;
    let headers: Vec<(String, String)> = lines
        .filter_map(|l| l.split_once(':'))
        .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
        .collect();
    let rest = &raw[end + 4..];
    let header = |n: &str| headers.iter().find(|(k, _)| k.eq_ignore_ascii_case(n)).map(|(_, v)| v.as_str());

    let body = if header("transfer-encoding").is_some_and(|v| v.eq_ignore_ascii_case("chunked")) {
        dechunk(rest, max_body)?
    } else if let Some(len) = header("content-length") {
        let len: usize = len.parse().map_err(|_| bad("bad content-length"))?;
        if len > max_body {
            return Err(bad("response too large"));
        }
        if rest.len() < len {
            return Err(bad("truncated body"));
        }
        rest[..len].to_vec()
    } else {
        if rest.len() > max_body {
            return Err(bad("response too large"));
        }
        rest.to_vec()
    };
    Ok(Response { status, headers, body })
}

fn dechunk(mut rest: &[u8], max_body: usize) -> Result<Vec<u8>, Error> {
    let bad = |m: &str| Error::Http(m.to_string());
    let mut out = Vec::new();
    loop {
        let eol = rest.windows(2).position(|w| w == b"\r\n").ok_or_else(|| bad("truncated chunk"))?;
        let size_str = std::str::from_utf8(&rest[..eol]).map_err(|_| bad("bad chunk size"))?;
        let size = usize::from_str_radix(size_str.split(';').next().unwrap_or("").trim(), 16).map_err(|_| bad("bad chunk size"))?;
        rest = &rest[eol + 2..];
        if size == 0 {
            return Ok(out);
        }
        if out.len() + size > max_body {
            return Err(bad("response too large"));
        }
        if rest.len() < size + 2 {
            return Err(bad("truncated chunk"));
        }
        out.extend_from_slice(&rest[..size]);
        rest = &rest[size + 2..];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_length_chunked_and_limits() {
        let r = parse(b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 5\r\n\r\nhelloEXTRA", 100).unwrap();
        assert_eq!((r.status, r.body.as_slice(), r.header("content-type")), (200, &b"hello"[..], Some("application/json")));
        let r = parse(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhello\r\n6;x=y\r\n world\r\n0\r\n\r\n", 100).unwrap();
        assert_eq!(r.body, b"hello world");
        assert!(parse(b"HTTP/1.1 200 OK\r\nContent-Length: 500\r\n\r\nx", 100).is_err());
        assert!(parse(b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nhi", 100).is_err());
        assert!(parse(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\nfff\r\nabc", 100).is_err());
        assert!(parse(b"SSH-2.0-OpenSSH\r\n\r\n", 100).is_err());
        let r = parse(b"HTTP/1.0 404 Not Found\r\n\r\nnope", 100).unwrap();
        assert_eq!((r.status, r.body.as_slice()), (404, &b"nope"[..]));
    }

    #[tokio::test]
    async fn sends_a_minimal_request_and_reads_the_reply() {
        let (client, mut server) = tokio::io::duplex(64 * 1024);
        let srv = tokio::spawn(async move {
            let mut req = vec![0u8; 4096];
            let n = server.read(&mut req).await.unwrap();
            server.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok").await.unwrap();
            drop(server);
            String::from_utf8(req[..n].to_vec()).unwrap()
        });
        let r = get_over(client, "relay.example:8443", "/v1/daily/demo", 1024).await.unwrap();
        let req = srv.await.unwrap();
        assert_eq!(r.body, b"ok");
        assert_eq!(req, "GET /v1/daily/demo HTTP/1.1\r\nHost: relay.example:8443\r\nUser-Agent: Mozilla/5.0\r\nAccept: application/json\r\nConnection: close\r\n\r\n");
        assert!(!req.to_lowercase().contains("cookie"));
    }

    #[tokio::test]
    async fn refuses_header_injection() {
        let (client, _server) = tokio::io::duplex(1024);
        assert!(get_over(client, "x\r\nEvil: 1", "/", 10).await.is_err());
    }
}
