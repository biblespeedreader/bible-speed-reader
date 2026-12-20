//! Networking for Bible Speed Reader. **Every request goes through Tor.**
//!
//! There is deliberately no code path that opens a direct connection: the only way out of this
//! crate is [`Tor::get`], which uses an embedded Arti client (the Tor Project's Rust Tor
//! implementation). If Tor can't bootstrap, requests fail — nothing falls back to a direct
//! connection. A test (`tests/no_direct_sockets.rs`) keeps it that way.
//!
//! * Hostnames are resolved by the Tor exit (or the onion-service protocol), never locally.
//! * Every stream gets its own circuit isolation, so requests can't be linked by exit relay.
//! * `.onion` addresses are supported; plain `http://` is allowed only for them.

pub mod http;
pub mod relay;

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use arti_client::config::{BoolOrAuto, TorClientConfigBuilder};
use arti_client::{StreamPrefs, TorClient};
use tokio_rustls::rustls::{self, pki_types::ServerName};

pub use http::Response;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Tor is not available: {0}")]
    TorUnavailable(String),
    #[error("Only https:// or http://….onion addresses are allowed: {0}")]
    UrlNotAllowed(String),
    #[error("Could not connect through Tor: {0}")]
    Connect(String),
    #[error("Secure connection failed: {0}")]
    Tls(String),
    #[error("Bad response: {0}")]
    Http(String),
    #[error("Timed out")]
    Timeout,
}

/// A bootstrapped Tor client.
pub struct Tor {
    client: Arc<TorClient<tor_rtcompat::PreferredRuntime>>,
    tls: tokio_rustls::TlsConnector,
}

/// Where Arti keeps its state/cache (consensus, guards). Must be private to this app.
pub struct TorDirs<'a> {
    pub state: &'a Path,
    pub cache: &'a Path,
}

impl Tor {
    /// Bootstrap a Tor client. This downloads the network consensus on first run (tens of seconds).
    pub async fn bootstrap(dirs: TorDirs<'_>) -> Result<Self, Error> {
        let config = TorClientConfigBuilder::from_directories(dirs.state, dirs.cache)
            .build()
            .map_err(|e| Error::TorUnavailable(e.to_string()))?;
        // Must be called inside a Tokio runtime (Tauri and the tests provide one).
        let client = TorClient::builder()
            .config(config)
            .create_bootstrapped()
            .await
            .map_err(|e| Error::TorUnavailable(e.to_string()))?;
        Ok(Self { client, tls: tls_connector() })
    }

    /// GET a URL through Tor with a fresh circuit. `max_bytes` caps the response body.
    pub async fn get(&self, url: &str, max_bytes: usize, timeout: Duration) -> Result<Response, Error> {
        let target = Target::parse(url)?;
        let mut prefs = StreamPrefs::new();
        prefs.isolate_every_stream();
        prefs.connect_to_onion_services(BoolOrAuto::Explicit(true));
        let work = async {
            let stream = self
                .client
                .connect_with_prefs((target.host.as_str(), target.port), &prefs)
                .await
                .map_err(|e| Error::Connect(e.to_string()))?;
            if target.tls {
                let name = ServerName::try_from(target.host.clone()).map_err(|e| Error::Tls(e.to_string()))?;
                let tls = self.tls.connect(name, stream).await.map_err(|e| Error::Tls(e.to_string()))?;
                http::get_over(tls, &target.host_header, &target.path, max_bytes).await
            } else {
                http::get_over(stream, &target.host_header, &target.path, max_bytes).await
            }
        };
        tokio::time::timeout(timeout, work).await.map_err(|_| Error::Timeout)?
    }
}

// ring stays the TLS crypto provider for 0.3.17 (publisher, 2026-12-17): rustls 0.23.48+ marks it
// deprecated for lacking post-quantum key exchange, but this connection already runs inside Tor, and
// aws-lc-rs would add a C/CMake build on every platform. Revisit when Tor goes post-quantum.
#[allow(deprecated)]
fn tls_connector() -> tokio_rustls::TlsConnector {
    let mut roots = rustls::RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    let config = rustls::ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .with_safe_default_protocol_versions()
        .expect("ring supports the default TLS versions")
        .with_root_certificates(roots)
        .with_no_client_auth();
    tokio_rustls::TlsConnector::from(Arc::new(config))
}

/// A URL we are willing to fetch.
#[derive(Debug, PartialEq)]
pub struct Target {
    pub tls: bool,
    pub host: String,
    pub port: u16,
    pub host_header: String,
    pub path: String,
}

impl Target {
    pub fn parse(url: &str) -> Result<Self, Error> {
        let u = url::Url::parse(url).map_err(|_| Error::UrlNotAllowed(url.into()))?;
        let host = u.host_str().ok_or_else(|| Error::UrlNotAllowed(url.into()))?.to_ascii_lowercase();
        let tls = match u.scheme() {
            "https" => true,
            "http" if host.ends_with(".onion") => false,
            _ => return Err(Error::UrlNotAllowed(url.into())),
        };
        if !u.username().is_empty() || u.password().is_some() {
            return Err(Error::UrlNotAllowed(url.into()));
        }
        let port = u.port_or_known_default().ok_or_else(|| Error::UrlNotAllowed(url.into()))?;
        let host_header = match u.port() { Some(p) => format!("{host}:{p}"), None => host.clone() };
        let path = match u.query() { Some(q) => format!("{}?{q}", u.path()), None => u.path().to_string() };
        Ok(Self { tls, host, port, host_header, path })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_https_or_onion_http() {
        let t = Target::parse("https://Relay.Example.org/v1/daily/demo").unwrap();
        assert_eq!((t.tls, t.host.as_str(), t.port, t.path.as_str()), (true, "relay.example.org", 443, "/v1/daily/demo"));
        let onion = "http://abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyz23.onion:8080/x?y=1";
        let t = Target::parse(onion).unwrap();
        assert_eq!((t.tls, t.port, t.host_header.ends_with(".onion:8080"), t.path.as_str()), (false, 8080, true, "/x?y=1"));
        for bad in ["http://example.org/", "ftp://x.onion/", "https://user:pw@example.org/", "file:///etc/passwd", "not a url"] {
            assert!(matches!(Target::parse(bad), Err(Error::UrlNotAllowed(_))), "{bad}");
        }
    }
}
