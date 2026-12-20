//! Byte-level compatibility with the JavaScript implementation, using the real packages in
//! `app/library/` and (when present) the publisher key in `keys/`.

use std::path::PathBuf;
use std::process::Command;

use bsr_core::package::{read_header, PackOptions, Signer, TrustedKey, Verification};
use bsr_core::{pack, unpack};
use serde_json::Value;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..").canonicalize().unwrap()
}

fn trusted_keys() -> Vec<TrustedKey> {
    let js = std::fs::read_to_string(root().join("app/js/trusted-keys.js")).unwrap();
    let re = regex::Regex::new(r#"name: "([^"]+)", publicKey: '([^']+)'"#).unwrap();
    re.captures_iter(&js).map(|c| TrustedKey { name: c[1].into(), public_key: c[2].into() }).collect()
}

fn library() -> Vec<(String, Vec<u8>)> {
    let index: Value = serde_json::from_slice(&std::fs::read(root().join("app/library/index.json")).unwrap()).unwrap();
    index["packages"].as_array().unwrap().iter().map(|p| {
        let f = p["file"].as_str().unwrap().to_string();
        let bytes = std::fs::read(root().join("app/library").join(&f)).unwrap();
        (f, bytes)
    }).collect()
}

#[test]
fn rust_opens_and_verifies_every_javascript_package() {
    let keys = trusted_keys();
    assert!(!keys.is_empty());
    for (file, bytes) in library() {
        let u = unpack(&bytes, None, &keys).unwrap_or_else(|e| panic!("{file}: {e}"));
        assert!(matches!(u.verification, Verification::Trusted { .. }), "{file} not trusted");
        assert!(u.content["books"].as_array().unwrap().len() >= 27, "{file}");
    }
}

#[test]
fn rust_signatures_are_identical_to_javascript_ones() {
    let key_path = root().join("keys/publisher.private.jwk");
    let Ok(jwk) = std::fs::read(&key_path) else {
        eprintln!("skipping: no publisher key at {}", key_path.display());
        return;
    };
    let signer = Signer::from_jwk(&serde_json::from_slice(&jwk).unwrap()).unwrap();
    for (file, bytes) in library() {
        let (js_header, _) = read_header(&bytes).unwrap();
        if js_header["publicKey"] != signer.public_key_b64().as_str() {
            // The library was re-signed with the (encrypted) release key: nothing to compare against.
            eprintln!("skipping {file}: not signed by the development key");
            continue;
        }
        let u = unpack(&bytes, None, &[]).unwrap();
        let ours = pack(&u.meta, &u.content, &signer, &PackOptions::default()).unwrap();
        let (rs_header, _) = read_header(&ours).unwrap();
        // Same canonical JSON -> same hash; Ed25519 is deterministic -> same signature.
        assert_eq!(rs_header["contentSha256"], js_header["contentSha256"], "{file} hash differs");
        assert_eq!(rs_header["signature"], js_header["signature"], "{file} signature differs");
        assert_eq!(rs_header["publicKey"], js_header["publicKey"]);
    }
}

#[test]
fn javascript_opens_rust_packages_plain_and_encrypted() {
    if Command::new("node").arg("--version").output().is_err() {
        eprintln!("skipping: node not installed");
        return;
    }
    let (_, kjv) = library().into_iter().find(|(f, _)| f == "kjv.bsr").unwrap();
    let u = unpack(&kjv, None, &[]).unwrap();
    let signer = bsr_core::generate_signing_key().unwrap();
    let dir = std::env::temp_dir().join(format!("bsr-compat-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let plain = dir.join("plain.bsr");
    let sealed = dir.join("sealed.bsr");
    std::fs::write(&plain, pack(&u.meta, &u.content, &signer, &PackOptions::default()).unwrap()).unwrap();
    std::fs::write(&sealed, pack(&u.meta, &u.content, &signer, &PackOptions { passphrase: Some("pässphrase ünïcode"), iterations: Some(2000) }).unwrap()).unwrap();

    let script = format!(
        r#"import {{ unpack }} from '{pkg}';
import {{ readFileSync }} from 'node:fs';
const keys = [{{ name: 'rust', publicKey: '{pk}' }}];
const a = await unpack(readFileSync('{plain}'), {{ trustedKeys: keys }});
// Same passphrase typed in decomposed form: NFC normalisation must make it match.
const b = await unpack(readFileSync('{sealed}'), {{ trustedKeys: keys, passphrase: 'pässphrase ünïcode'.normalize('NFD') }});
console.log(JSON.stringify([a.verification.status, b.verification.status, a.content.books.length, b.content.books[42].chapters[2][15].slice(0, 20)]));"#,
        pkg = root().join("app/js/package.js").display(),
        pk = signer.public_key_b64(),
        plain = plain.display(),
        sealed = sealed.display(),
    );
    let out = Command::new("node").args(["--input-type=module", "-e", &script]).output().unwrap();
    std::fs::remove_dir_all(&dir).ok();
    assert!(out.status.success(), "node failed: {}", String::from_utf8_lossy(&out.stderr));
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), r#"["trusted","trusted",66,"For God so loved the"]"#);
}
