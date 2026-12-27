//! Voice packs (`.bsv`): voice files the reader adds to the app afterwards (the International
//! "Lite" app ships without voices, and the full app can add the international ones).
//!
//! ```text
//! "BSV1" | header length (u32, little-endian) | header (JSON) | each file's bytes, in order
//! ```
//!
//! The header is `{"format":"bsv1","title":…,"lang":…,"files":[{"name","size","sha256"}]}`.
//!
//! A pack carries no signature of its own. The app accepts a pack only if every file in it is a
//! voice file the app already knows, with the SHA-256 written in its own voice list
//! (`voices/voices.json`, built into the signed app). So an altered pack is refused, and a pack can
//! only ever add voices the app's publisher chose. The pack stays whole after it's added, so it
//! can be shared on to the next phone as it is.

use std::collections::HashMap;
use std::io::{Read, Write};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::package::Error;

pub const MAGIC: &[u8; 4] = b"BSV1";
const MAX_HEADER: u32 = 64 * 1024;
const MAX_FILES: usize = 16;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackFile {
    pub name: String,
    pub size: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Header {
    pub format: String,
    pub title: String,
    pub lang: String,
    pub files: Vec<PackFile>,
}

fn bad(m: impl Into<String>) -> Error {
    Error::Format(m.into())
}

/// Voice file names are plain names like `ar_JO-clartts-medium.onnx`, never paths.
pub fn valid_file_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 100
        && !name.starts_with('.')
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// SHA-256 as lowercase hex.
pub fn sha256_hex(data: &[u8]) -> String {
    hex(&Sha256::digest(data))
}

/// Every voice file the app knows, with its SHA-256: `{file name: hex}`, from `voices.json`
/// (`english.sha256`, `mandarin.sha256` and each `piper[].sha256`).
pub fn pins(manifest: &serde_json::Value) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let mut add = |v: &serde_json::Value| {
        for (k, h) in v["sha256"].as_object().into_iter().flatten() {
            if let Some(h) = h.as_str() {
                out.insert(k.clone(), h.to_ascii_lowercase());
            }
        }
    };
    add(&manifest["english"]);
    add(&manifest["mandarin"]);
    manifest["piper"].as_array().into_iter().flatten().for_each(&mut add);
    out
}

/// Write a pack. `files`: (name, bytes) in order. Each file must be pinned in `pins` and match.
pub fn write(out: &mut impl Write, title: &str, lang: &str, files: &[(&str, &[u8])], pins: &HashMap<String, String>) -> Result<Header, Error> {
    let mut list = Vec::new();
    for (name, data) in files {
        if !valid_file_name(name) {
            return Err(bad(format!("bad voice file name {name}")));
        }
        let sha = hex(&Sha256::digest(data));
        match pins.get(*name) {
            Some(p) if *p == sha => {}
            Some(_) => return Err(bad(format!("{name} doesn't match the checksum in voices.json"))),
            None => return Err(bad(format!("{name} has no checksum in voices.json"))),
        }
        list.push(PackFile { name: name.to_string(), size: data.len() as u64, sha256: sha });
    }
    if list.is_empty() || list.len() > MAX_FILES {
        return Err(bad("a voice pack holds 1 to 16 files"));
    }
    let header = Header { format: "bsv1".into(), title: title.into(), lang: lang.into(), files: list };
    let json = serde_json::to_vec(&header).map_err(|e| bad(e.to_string()))?;
    let io = |e: std::io::Error| bad(e.to_string());
    out.write_all(MAGIC).map_err(io)?;
    out.write_all(&(json.len() as u32).to_le_bytes()).map_err(io)?;
    out.write_all(&json).map_err(io)?;
    for (_, data) in files {
        out.write_all(data).map_err(io)?;
    }
    Ok(header)
}

/// Read a pack's header: the header and where the first file starts.
pub fn read_header(r: &mut impl Read) -> Result<(Header, u64), Error> {
    let not_pack = || bad("This isn't a voice pack (.bsv).");
    let mut head = [0u8; 8];
    r.read_exact(&mut head).map_err(|_| not_pack())?;
    if &head[..4] != MAGIC {
        return Err(not_pack());
    }
    let len = u32::from_le_bytes(head[4..].try_into().unwrap());
    if len == 0 || len > MAX_HEADER {
        return Err(not_pack());
    }
    let mut json = vec![0; len as usize];
    r.read_exact(&mut json).map_err(|_| not_pack())?;
    let h: Header = serde_json::from_slice(&json).map_err(|_| not_pack())?;
    if h.format != "bsv1" || h.files.is_empty() || h.files.len() > MAX_FILES || h.title.len() > 200 || h.lang.len() > 16 {
        return Err(not_pack());
    }
    let mut seen = std::collections::HashSet::new();
    for f in &h.files {
        if !valid_file_name(&f.name) || !seen.insert(f.name.as_str()) || f.sha256.len() != 64 {
            return Err(not_pack());
        }
    }
    Ok((h, 8 + len as u64))
}

/// Each file's (name, offset, size) in the pack.
pub fn layout(h: &Header, start: u64) -> Vec<(String, u64, u64)> {
    let mut at = start;
    h.files.iter().map(|f| {
        let r = (f.name.clone(), at, f.size);
        at += f.size;
        r
    }).collect()
}

/// Check a whole pack as it's read: every file pinned in `pins` with the same SHA-256, sizes
/// right, nothing after the last file. Reads in 1 MiB steps, so a big pack needs little memory.
pub fn verify(r: &mut impl Read, pins: &HashMap<String, String>) -> Result<Header, Error> {
    let (h, _) = read_header(r)?;
    let mut buf = vec![0u8; 1 << 20];
    for f in &h.files {
        let want = pins.get(&f.name).ok_or_else(|| bad(format!("{} isn't one of this app's voices.", f.name)))?;
        if *want != f.sha256.to_ascii_lowercase() {
            return Err(Error::Tampered(format!("{} has been changed: it isn't the voice this app expects.", f.name)));
        }
        let mut left = f.size;
        let mut sha = Sha256::new();
        while left > 0 {
            let n = left.min(buf.len() as u64) as usize;
            r.read_exact(&mut buf[..n]).map_err(|_| bad("The voice pack is incomplete (cut short while copying?)."))?;
            sha.update(&buf[..n]);
            left -= n as u64;
        }
        if hex(&sha.finalize()) != *want {
            return Err(Error::Tampered(format!("{} has been changed: it isn't the voice this app expects.", f.name)));
        }
    }
    if r.read(&mut buf[..1]).map_err(|e| bad(e.to_string()))? != 0 {
        return Err(bad("The voice pack has extra data at the end."));
    }
    Ok(h)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pins_for(files: &[(&str, &[u8])]) -> HashMap<String, String> {
        files.iter().map(|(n, d)| (n.to_string(), hex(&Sha256::digest(d)))).collect()
    }

    #[test]
    fn writes_reads_and_verifies() {
        let files: [(&str, &[u8]); 2] = [("x.onnx", b"model bytes"), ("x.onnx.json", b"{}")];
        let pins = pins_for(&files);
        let mut out = Vec::new();
        write(&mut out, "Test voice", "ar", &files, &pins).unwrap();
        let h = verify(&mut out.as_slice(), &pins).unwrap();
        assert_eq!(h.lang, "ar");
        let (h2, start) = read_header(&mut out.as_slice()).unwrap();
        let l = layout(&h2, start);
        assert_eq!(&out[l[0].1 as usize..][..l[0].2 as usize], b"model bytes");
        assert_eq!(&out[l[1].1 as usize..][..l[1].2 as usize], b"{}");
    }

    /// Voice packs arrive hand to hand too: thousands of randomly damaged packs must each be
    /// refused (never a panic), and none may verify unless its files are exactly the pinned ones.
    #[test]
    fn randomly_damaged_packs_never_crash_or_verify() {
        let files: [(&str, &[u8]); 2] = [("x.onnx", b"model bytes, model bytes"), ("x.onnx.json", b"{\"a\":1}")];
        let pins = pins_for(&files);
        let mut good = Vec::new();
        write(&mut good, "Test voice", "ar", &files, &pins).unwrap();
        let mut seed = 0x2545_f491_4f6c_dd1du64;
        let mut rnd = move |n: usize| { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; (seed % n.max(1) as u64) as usize };
        for i in 0..5000 {
            let mut b = good.clone();
            match rnd(5) {
                0 => for _ in 0..1 + rnd(4) { let at = rnd(b.len()); b[at] ^= 1 << rnd(8); },
                1 => b.truncate(rnd(b.len())),
                2 => { b = (0..rnd(2048)).map(|_| rnd(256) as u8).collect(); }
                3 => { let at = 4 + rnd(4); b[at] = rnd(256) as u8; } // the header's length
                _ => b.extend((0..1 + rnd(32)).map(|_| rnd(256) as u8)),
            }
            let r = std::panic::catch_unwind(|| verify(&mut b.as_slice(), &pins));
            match r {
                Err(_) => panic!("case {i}: the reader panicked"),
                // Accepted only with every file exactly as pinned (the title and language aren't
                // pinned: they're only shown in the add-ons list).
                Ok(Ok(h)) => {
                    let (h2, start) = read_header(&mut b.as_slice()).unwrap();
                    assert_eq!(h.files.len(), files.len(), "case {i}");
                    for ((name, off, size), (n0, d0)) in layout(&h2, start).iter().zip(files.iter()) {
                        assert_eq!((name.as_str(), &b[*off as usize..(*off + *size) as usize]), (*n0, *d0), "case {i}: a changed file verified");
                    }
                }
                Ok(Err(_)) => {}
            }
        }
    }

    #[test]
    fn refuses_changed_unknown_short_and_long() {
        let files: [(&str, &[u8]); 1] = [("x.onnx", b"model bytes")];
        let pins = pins_for(&files);
        let mut out = Vec::new();
        write(&mut out, "T", "fa", &files, &pins).unwrap();
        let mut changed = out.clone();
        *changed.last_mut().unwrap() ^= 1;
        assert_eq!(verify(&mut changed.as_slice(), &pins).unwrap_err().code(), "tampered");
        assert!(verify(&mut &out[..out.len() - 1], &pins).is_err());
        let mut long = out.clone();
        long.push(0);
        assert!(verify(&mut long.as_slice(), &pins).is_err());
        assert!(verify(&mut out.as_slice(), &HashMap::new()).is_err());
        let other = pins_for(&[("x.onnx", b"other")]);
        assert_eq!(verify(&mut out.as_slice(), &other).unwrap_err().code(), "tampered");
        assert!(write(&mut Vec::new(), "T", "fa", &[("x.onnx", b"other")], &pins).is_err());
        assert!(read_header(&mut &b"BSR1\0\0\0\0"[..]).is_err());
    }

    #[test]
    fn file_names_are_plain() {
        for ok in ["kokoro.onnx", "ar_JO-clartts-medium.onnx.json"] {
            assert!(valid_file_name(ok));
        }
        for bad in ["", ".x", "../x", "a/b", "a\\b", "a b", &"x".repeat(101)] {
            assert!(!valid_file_name(bad), "{bad}");
        }
    }

    #[test]
    fn pins_come_from_the_real_voice_list() {
        let m: serde_json::Value = serde_json::from_str(include_str!("../../../../voices/voices.json")).unwrap();
        let p = pins(&m);
        for (k, h) in &p {
            assert!(valid_file_name(k) && h.len() == 64, "{k}");
        }
        // Every voice file the app can use has a checksum, so every voice can come as a pack.
        let mut names = vec![m["english"]["model"].as_str().unwrap(), m["english"]["voices"].as_str().unwrap()];
        names.extend(["model", "voices", "g2p"].map(|k| m["mandarin"][k].as_str().unwrap()));
        for v in m["piper"].as_array().unwrap() {
            names.extend([v["model"].as_str().unwrap(), v["config"].as_str().unwrap()]);
        }
        for n in names {
            assert!(p.contains_key(n), "no checksum for {n}");
        }
    }
}
