//! `.bsr` packages: signed (Ed25519), compressed (gzip), optionally encrypted (AES-256-GCM).
//!
//! ```text
//! "BSR1" | u32 BE header length | header JSON | payload
//! payload   = gzip(canonical content JSON)                 (plain)
//!           = AES-256-GCM(gzip(canonical content JSON))     (encrypted)
//! signature = Ed25519("BSR1-SIGNATURE\n" + canonical(meta) + "\n" + b64(sha256(canonical content)))
//! ```
//!
//! The signature covers the metadata and the hash of the uncompressed content, so it proves who
//! published the text however it was transported or re-encrypted. Encrypted packages seal the
//! metadata, hash, signature and publisher key inside the ciphertext as well.

use std::io::{Read, Write};

use aes_gcm::aead::{Aead, KeyInit, Nonce as AeadNonce};
use aes_gcm::Aes256Gcm;

type Nonce = AeadNonce<Aes256Gcm>;
use base64::prelude::*;
use ed25519_dalek::{Signature, Signer as _, SigningKey, Verifier as _, VerifyingKey};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use unicode_normalization::UnicodeNormalization;

use crate::canonical::canonical_json;

const MAGIC: &[u8; 4] = b"BSR1";
const SIG_CONTEXT: &str = "BSR1-SIGNATURE\n";
pub const PBKDF2_ITERATIONS: u32 = 600_000;
/// Refuse absurd work factors in untrusted headers (a cheap denial-of-service otherwise).
const MAX_ITERATIONS: u32 = 10_000_000;
/// Refuse decompression bombs: no Bible is anywhere near this size uncompressed.
const MAX_CONTENT_BYTES: u64 = 64 * 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// Not a package, unsupported version, truncated, or malformed header.
    #[error("{0}")]
    Format(String),
    /// Encrypted and no / wrong passphrase.
    #[error("{0}")]
    Passphrase(String),
    /// Signature or hash mismatch: the text or its details were modified.
    #[error("{0}")]
    Tampered(String),
    #[error("{0}")]
    Key(String),
}

impl Error {
    /// Matches `PackageError.code` in the JavaScript implementation.
    pub fn code(&self) -> &'static str {
        match self {
            Error::Format(_) => "format",
            Error::Passphrase(_) => "passphrase",
            Error::Tampered(_) => "tampered",
            Error::Key(_) => "key",
        }
    }
}

fn format_err(m: impl Into<String>) -> Error {
    Error::Format(m.into())
}

pub struct Signer {
    key: SigningKey,
}

/// Never prints the secret: only the public key's fingerprint.
impl std::fmt::Debug for Signer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Signer({})", key_fingerprint(&self.public_key_b64()))
    }
}

impl Signer {
    pub fn public_key_b64(&self) -> String {
        BASE64_STANDARD.encode(self.key.verifying_key().to_bytes())
    }

    /// Load the Ed25519 private key JWK written by `keygen` (`{"kty":"OKP","crv":"Ed25519","d":..,"x":..}`).
    pub fn from_jwk(jwk: &Value) -> Result<Self, Error> {
        if jwk["kty"] != "OKP" || jwk["crv"] != "Ed25519" {
            return Err(Error::Key("not an Ed25519 JWK".into()));
        }
        let d = jwk["d"].as_str().ok_or_else(|| Error::Key("JWK has no private part".into()))?;
        let d: [u8; 32] = BASE64_URL_SAFE_NO_PAD
            .decode(d)
            .ok()
            .and_then(|v| v.try_into().ok())
            .ok_or_else(|| Error::Key("bad private key".into()))?;
        let key = SigningKey::from_bytes(&d);
        if let Some(x) = jwk["x"].as_str() {
            if BASE64_URL_SAFE_NO_PAD.decode(x).ok().as_deref() != Some(&key.verifying_key().to_bytes()[..]) {
                return Err(Error::Key("JWK public and private parts don't match".into()));
            }
        }
        Ok(Self { key })
    }

    pub(crate) fn signing_key(&self) -> &SigningKey {
        &self.key
    }

    /// The 32-byte private seed. Handle with care (callers wrap it in `Zeroizing`).
    pub fn seed(&self) -> [u8; 32] {
        self.key.to_bytes()
    }

    pub fn from_seed(seed: &[u8]) -> Result<Self, Error> {
        let seed: [u8; 32] = seed.try_into().map_err(|_| Error::Key("bad private key length".into()))?;
        Ok(Self { key: SigningKey::from_bytes(&seed) })
    }

    pub fn to_jwk(&self) -> Value {
        json!({
            "kty": "OKP", "crv": "Ed25519",
            "d": BASE64_URL_SAFE_NO_PAD.encode(self.key.to_bytes()),
            "x": BASE64_URL_SAFE_NO_PAD.encode(self.key.verifying_key().to_bytes()),
            "key_ops": ["sign"], "ext": true,
        })
    }
}

pub fn generate_signing_key() -> Result<Signer, Error> {
    let mut seed = [0u8; 32];
    getrandom::fill(&mut seed).map_err(|e| Error::Key(format!("no system randomness: {e}")))?;
    Ok(Signer { key: SigningKey::from_bytes(&seed) })
}

/// Short human-checkable fingerprint, e.g. `1edc-328d-7d40-84f2`.
pub fn key_fingerprint(public_key_b64: &str) -> String {
    let raw = BASE64_STANDARD.decode(public_key_b64).unwrap_or_default();
    let h = Sha256::digest(raw);
    let hex: String = h[..8].iter().map(|b| format!("{b:02x}")).collect();
    hex.as_bytes().chunks(4).map(|c| std::str::from_utf8(c).unwrap()).collect::<Vec<_>>().join("-")
}

fn signed_message(meta: &Value, content_hash_b64: &str) -> Vec<u8> {
    format!("{SIG_CONTEXT}{}\n{content_hash_b64}", canonical_json(meta)).into_bytes()
}

fn derive_key(passphrase: &str, salt: &[u8], iterations: u32) -> Aes256Gcm {
    // The normalized passphrase and the derived key are wiped from memory when done.
    let normalized: zeroize::Zeroizing<String> = zeroize::Zeroizing::new(passphrase.nfc().collect());
    let mut key = zeroize::Zeroizing::new([0u8; 32]);
    pbkdf2::pbkdf2_hmac::<Sha256>(normalized.as_bytes(), salt, iterations, &mut *key);
    Aes256Gcm::new_from_slice(&*key).expect("32-byte key")
}

fn random<const N: usize>() -> Result<[u8; N], Error> {
    let mut b = [0u8; N];
    getrandom::fill(&mut b).map_err(|e| Error::Key(format!("no system randomness: {e}")))?;
    Ok(b)
}

fn nonce(bytes: &[u8]) -> Result<Nonce, Error> {
    Nonce::try_from(bytes).map_err(|_| format_err("bad IV length"))
}

#[derive(Default)]
pub struct PackOptions<'a> {
    pub passphrase: Option<&'a str>,
    pub iterations: Option<u32>,
}

/// Build a package. `meta` and `content` are the JSON objects from an importer.
pub fn pack(meta: &Value, content: &Value, signer: &Signer, opts: &PackOptions) -> Result<Vec<u8>, Error> {
    let json = canonical_json(content).into_bytes();
    let content_sha256 = BASE64_STANDARD.encode(Sha256::digest(&json));
    let signature = BASE64_STANDARD.encode(signer.key.sign(&signed_message(meta, &content_sha256)).to_bytes());
    let public_key = signer.public_key_b64();

    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
    gz.write_all(&json).map_err(|e| format_err(e.to_string()))?;
    let mut payload = gz.finish().map_err(|e| format_err(e.to_string()))?;

    let header = match opts.passphrase {
        None => json!({
            "format": 1, "meta": meta, "encryption": null, "contentSha256": content_sha256,
            "publicKey": public_key, "signature": signature,
        }),
        Some(pass) => {
            let salt: [u8; 16] = random()?;
            let iv: [u8; 12] = random()?;
            let meta_iv: [u8; 12] = random()?;
            let iterations = opts.iterations.unwrap_or(PBKDF2_ITERATIONS);
            let cipher = derive_key(pass, &salt, iterations);
            payload = cipher
                .encrypt(&nonce(&iv)?, payload.as_slice())
                .map_err(|_| format_err("encryption failed"))?;
            let inner = json!({"meta": meta, "contentSha256": content_sha256, "signature": signature, "publicKey": public_key});
            let sealed = cipher
                .encrypt(&nonce(&meta_iv)?, inner.to_string().as_bytes())
                .map_err(|_| format_err("encryption failed"))?;
            json!({
                "format": 1, "meta": null, "contentSha256": null, "publicKey": null, "signature": null,
                "sealedMeta": BASE64_STANDARD.encode(sealed),
                "encryption": {
                    "alg": "AES-256-GCM", "kdf": "PBKDF2-SHA256", "iterations": iterations,
                    "salt": BASE64_STANDARD.encode(salt), "iv": BASE64_STANDARD.encode(iv),
                    "metaIv": BASE64_STANDARD.encode(meta_iv),
                },
            })
        }
    };

    let header = header.to_string().into_bytes();
    let mut out = Vec::with_capacity(8 + header.len() + payload.len());
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&(header.len() as u32).to_be_bytes());
    out.extend_from_slice(&header);
    out.extend_from_slice(&payload);
    Ok(out)
}

/// Parse the outer header without decrypting or verifying anything.
pub fn read_header(bytes: &[u8]) -> Result<(Value, &[u8]), Error> {
    if bytes.len() < 8 || &bytes[..4] != MAGIC {
        return Err(format_err("Not a Bible Speed Reader package (.bsr)."));
    }
    let len = u32::from_be_bytes(bytes[4..8].try_into().unwrap()) as usize;
    let end = 8usize.checked_add(len).filter(|&e| e <= bytes.len()).ok_or_else(|| format_err("Package is truncated."))?;
    let header: Value = serde_json::from_slice(&bytes[8..end]).map_err(|_| format_err("Package header is damaged."))?;
    if header["format"] != 1 {
        return Err(format_err(format!("Unsupported package format {}.", header["format"])));
    }
    Ok((header, &bytes[end..]))
}

pub fn is_encrypted(bytes: &[u8]) -> Result<bool, Error> {
    Ok(!read_header(bytes)?.0["encryption"].is_null())
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct TrustedKey {
    pub name: String,
    #[serde(rename = "publicKey")]
    pub public_key: String,
}

/// Parse the trusted-key list from `app/js/trusted-keys.js` — the single source of truth shared
/// by the web UI, the app and the CLI. Lines look like `{ name: "…", publicKey: '…' },`.
pub fn trusted_keys_from_js(js: &str) -> Vec<TrustedKey> {
    let mut keys = Vec::new();
    for line in js.lines().filter(|l| l.contains("publicKey:") && !l.trim_start().starts_with("//")) {
        let grab = |field: &str| -> Option<String> {
            let rest = line.split(field).nth(1)?.trim_start();
            let q = rest.chars().next().filter(|c| matches!(c, '"' | '\''))?;
            Some(rest[1..].split(q).next()?.to_string())
        };
        if let (Some(name), Some(public_key)) = (grab("name:"), grab("publicKey:")) {
            if BASE64_STANDARD.decode(&public_key).is_ok_and(|k| k.len() == 32) {
                keys.push(TrustedKey { name, public_key });
            }
        }
    }
    keys
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "status", rename_all = "lowercase")]
pub enum Verification {
    Trusted { publisher: String, fingerprint: String },
    Untrusted { fingerprint: String },
}

/// A verified package whose content is still its JSON text, exactly as signed (for the app, which
/// parses it once in the WebView; efficiency audit 2026-12-28).
#[derive(Debug)]
pub struct UnpackedRaw {
    pub meta: Value,
    pub content_json: Vec<u8>,
    pub verification: Verification,
}

#[derive(Debug)]
pub struct Unpacked {
    pub meta: Value,
    pub content: Value,
    pub verification: Verification,
}

fn b64_field(v: &Value, name: &str) -> Result<Vec<u8>, Error> {
    v[name]
        .as_str()
        .and_then(|s| BASE64_STANDARD.decode(s).ok())
        .ok_or_else(|| format_err(format!("Package header field {name} is missing or invalid.")))
}

/// Open, decrypt if needed, and verify a package. Fails unless the signature is valid.
pub fn unpack(bytes: &[u8], passphrase: Option<&str>, trusted: &[TrustedKey]) -> Result<Unpacked, Error> {
    let u = unpack_raw(bytes, passphrase, trusted)?;
    let content: Value = serde_json::from_slice(&u.content_json).map_err(|_| Error::Tampered("Package content is not valid.".into()))?;
    Ok(Unpacked { meta: u.meta, content, verification: u.verification })
}

/// As `unpack`, with the content left as its verified JSON text. The text is still checked to be
/// valid JSON (without building it in memory).
pub fn unpack_raw(bytes: &[u8], passphrase: Option<&str>, trusted: &[TrustedKey]) -> Result<UnpackedRaw, Error> {
    let (header, payload) = read_header(bytes)?;
    let mut sealed = header.clone();
    let compressed: std::borrow::Cow<'_, [u8]>;

    if let Some(enc) = header["encryption"].as_object() {
        let pass = passphrase.ok_or_else(|| Error::Passphrase("This package is encrypted. A passphrase is required.".into()))?;
        let enc = Value::Object(enc.clone());
        let iterations = enc["iterations"].as_u64().filter(|&n| n >= 1 && n <= MAX_ITERATIONS as u64)
            .ok_or_else(|| format_err("Package asks for an unreasonable key-derivation cost."))? as u32;
        let cipher = derive_key(pass, &b64_field(&enc, "salt")?, iterations);
        let wrong = || Error::Passphrase("Wrong passphrase, or the file is damaged.".into());
        let inner = cipher.decrypt(&nonce(&b64_field(&enc, "metaIv")?)?, b64_field(&header, "sealedMeta")?.as_slice()).map_err(|_| wrong())?;
        sealed = serde_json::from_slice(&inner).map_err(|_| wrong())?;
        compressed = cipher.decrypt(&nonce(&b64_field(&enc, "iv")?)?, payload).map_err(|_| wrong())?.into();
    } else {
        compressed = std::borrow::Cow::Borrowed(payload); // not encrypted: no copy needed
    }

    let mut json = Vec::new();
    flate2::read::GzDecoder::new(&compressed[..])
        .take(MAX_CONTENT_BYTES + 1)
        .read_to_end(&mut json)
        .map_err(|_| Error::Tampered("Package content is corrupted.".into()))?;
    if json.len() as u64 > MAX_CONTENT_BYTES {
        return Err(Error::Tampered("Package content is too large.".into()));
    }

    let meta = sealed["meta"].clone();
    let content_sha256 = sealed["contentSha256"].as_str().unwrap_or_default().to_string();
    if BASE64_STANDARD.encode(Sha256::digest(&json)) != content_sha256 {
        return Err(Error::Tampered("Text does not match its signature — it has been modified.".into()));
    }

    let public_key = sealed["publicKey"].as_str().unwrap_or_default().to_string();
    let bad_sig = || Error::Tampered("Signature is invalid — the text or its details have been modified.".into());
    let pk: [u8; 32] = BASE64_STANDARD.decode(&public_key).ok().and_then(|v| v.try_into().ok()).ok_or_else(bad_sig)?;
    let vk = VerifyingKey::from_bytes(&pk).map_err(|_| bad_sig())?;
    let sig = BASE64_STANDARD
        .decode(sealed["signature"].as_str().unwrap_or_default())
        .ok()
        .and_then(|s| Signature::from_slice(&s).ok())
        .ok_or_else(bad_sig)?;
    vk.verify(&signed_message(&meta, &content_sha256), &sig).map_err(|_| bad_sig())?;

    serde_json::from_slice::<serde::de::IgnoredAny>(&json).map_err(|_| Error::Tampered("Package content is not valid.".into()))?;
    let fingerprint = key_fingerprint(&public_key);
    let verification = match trusted.iter().find(|k| k.public_key == public_key) {
        Some(k) => Verification::Trusted { publisher: k.name.clone(), fingerprint },
        None => Verification::Untrusted { fingerprint },
    };
    Ok(UnpackedRaw { meta, content_json: json, verification })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> (Value, Value) {
        (
            json!({"id": "t", "name": "Test", "abbr": "TST", "lang": "en", "dir": "ltr", "license": "Public Domain"}),
            json!({"books": [{"id": "GEN", "chapters": [["In the beginning God created the heaven and the earth.", "And the earth was without form."]]}]}),
        )
    }

    fn splice(bytes: &[u8], header: &Value, payload: &[u8]) -> Vec<u8> {
        let h = header.to_string().into_bytes();
        [&bytes[..4], &(h.len() as u32).to_be_bytes()[..], &h, payload].concat()
    }

    /// Packages arrive hand to hand, so a damaged or hostile file must never crash the reader, and
    /// nothing changed may still pass as signed by a trusted key. Thousands of mutated packages.
    #[test]
    fn damaged_and_hostile_packages_never_crash_or_verify() {
        let (meta, content) = sample();
        let s = generate_signing_key().unwrap();
        let me = [TrustedKey { name: "Me".into(), public_key: s.public_key_b64() }];
        let plain = pack(&meta, &content, &s, &PackOptions::default()).unwrap();
        let sealed = pack(&meta, &content, &s, &PackOptions { passphrase: Some("pass phrase"), iterations: Some(1000) }).unwrap();
        let mut seed = 0x9e37_79b9_7f4a_7c15u64;
        let mut rnd = move |n: usize| { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; (seed % n.max(1) as u64) as usize };
        for i in 0..4000 {
            let (orig, pass) = if i % 10 == 0 { (&sealed, Some("pass phrase")) } else { (&plain, None) };
            let mut b = orig.clone();
            match rnd(6) {
                0 => for _ in 0..=rnd(8) { let at = rnd(b.len()); b[at] ^= 1 << rnd(8); },
                1 => b.truncate(rnd(b.len())),
                2 => { let at = rnd(b.len()); let junk: Vec<u8> = (0..rnd(64)).map(|_| rnd(256) as u8).collect(); b.splice(at..at, junk); }
                3 => { let n = [0u32, 1, 2, u32::MAX, b.len() as u32, (b.len() + 1) as u32][rnd(6)]; b[4..8].copy_from_slice(&n.to_be_bytes()); }
                4 => b = (0..rnd(300)).map(|_| rnd(256) as u8).collect(),
                _ => {
                    let (mut h, _) = read_header(orig).unwrap();
                    let keys = ["format", "meta", "encryption", "contentSha256", "signature", "publicKey"];
                    let odd = [json!(null), json!(-1), json!("x"), json!([]), json!({}), json!(u64::MAX), json!("A".repeat(5000))];
                    h[keys[rnd(keys.len())]] = odd[rnd(odd.len())].clone();
                    let start = 8 + u32::from_be_bytes(orig[4..8].try_into().unwrap()) as usize;
                    b = splice(orig, &h, &orig[start..]);
                }
            }
            let r = std::panic::catch_unwind(|| unpack(&b, pass, &me));
            let r = r.unwrap_or_else(|_| panic!("crashed on case {i}: {} bytes", b.len()));
            if let Ok(u) = r {
                if matches!(u.verification, Verification::Trusted { .. }) {
                    assert_eq!((&u.meta, &u.content), (&meta, &content), "case {i}: a changed package verified");
                }
            }
        }
    }

    #[test]
    fn round_trip_and_trust() {
        let (meta, content) = sample();
        let s = generate_signing_key().unwrap();
        let bytes = pack(&meta, &content, &s, &PackOptions::default()).unwrap();
        let me = [TrustedKey { name: "Me".into(), public_key: s.public_key_b64() }];
        let u = unpack(&bytes, None, &me).unwrap();
        assert_eq!(u.content, content);
        assert_eq!(u.meta, meta);
        assert!(matches!(u.verification, Verification::Trusted { ref publisher, .. } if publisher == "Me"));
        assert!(matches!(unpack(&bytes, None, &[]).unwrap().verification, Verification::Untrusted { .. }));
    }

    #[test]
    fn detects_swapped_content_and_edited_meta() {
        let (meta, content) = sample();
        let s = generate_signing_key().unwrap();
        let good = pack(&meta, &content, &s, &PackOptions::default()).unwrap();
        let mut forged_content = content.clone();
        forged_content["books"][0]["chapters"][0][0] = json!("In the beginning nobody created anything.");
        let forged = pack(&meta, &forged_content, &s, &PackOptions::default()).unwrap();
        let (gh, _) = read_header(&good).unwrap();
        let (_, fp) = read_header(&forged).unwrap();
        assert_eq!(unpack(&splice(&good, &gh, fp), None, &[]).unwrap_err().code(), "tampered");

        let (mut h, p) = read_header(&good).unwrap();
        h["meta"]["name"] = json!("Altered");
        assert_eq!(unpack(&splice(&good, &h, p), None, &[]).unwrap_err().code(), "tampered");

        let mut flipped = good.clone();
        let n = flipped.len();
        flipped[n - 20] ^= 0xff;
        assert_eq!(unpack(&flipped, None, &[]).unwrap_err().code(), "tampered");
    }

    #[test]
    fn encrypted_hides_everything_and_needs_passphrase() {
        let (meta, content) = sample();
        let s = generate_signing_key().unwrap();
        let opts = PackOptions { passphrase: Some("correct horse battery"), iterations: Some(1000) };
        let bytes = pack(&meta, &content, &s, &opts).unwrap();
        assert!(is_encrypted(&bytes).unwrap());
        let raw = String::from_utf8_lossy(&bytes);
        for leak in ["Test", "TST", "beginning", &s.public_key_b64()] {
            assert!(!raw.contains(leak), "leaks {leak}");
        }
        assert_eq!(unpack(&bytes, None, &[]).unwrap_err().code(), "passphrase");
        assert_eq!(unpack(&bytes, Some("wrong"), &[]).unwrap_err().code(), "passphrase");
        assert_eq!(unpack(&bytes, Some("correct horse battery"), &[]).unwrap().content, content);
        // The app's path: the same verified content, as its signed JSON text.
        let raw = unpack_raw(&bytes, Some("correct horse battery"), &[]).unwrap();
        assert_eq!(serde_json::from_slice::<Value>(&raw.content_json).unwrap(), content);
    }

    #[test]
    fn rejects_garbage_and_hostile_headers() {
        assert_eq!(unpack(b"hello world", None, &[]).unwrap_err().code(), "format");
        let mut truncated = b"BSR1".to_vec();
        truncated.extend_from_slice(&u32::MAX.to_be_bytes());
        assert_eq!(unpack(&truncated, None, &[]).unwrap_err().code(), "format");
        let (meta, content) = sample();
        let s = generate_signing_key().unwrap();
        let bytes = pack(&meta, &content, &s, &PackOptions { passphrase: Some("pass phrase"), iterations: Some(1000) }).unwrap();
        let (mut h, p) = read_header(&bytes).unwrap();
        h["encryption"]["iterations"] = json!(4_000_000_000u64);
        assert_eq!(unpack(&splice(&bytes, &h, p), Some("pass phrase"), &[]).unwrap_err().code(), "format");
    }

    #[test]
    fn parses_trusted_keys_js() {
        let js = "export const TRUSTED_KEYS = [\n  { name: \"Dev key\", publicKey: 'GfPqgyR/L6wmjMAs7SGLSBSbybyDr4w85lBWvDTDCG8=' },\n  // { name: \"Old\", publicKey: 'AAAA' },\n  { name: 'Bad', publicKey: 'AAAA' },\n];";
        let k = trusted_keys_from_js(js);
        assert_eq!(k.len(), 1);
        assert_eq!(k[0].name, "Dev key");
    }

    #[test]
    fn jwk_round_trip_and_fingerprint_format() {
        let s = generate_signing_key().unwrap();
        let back = Signer::from_jwk(&s.to_jwk()).unwrap();
        assert_eq!(back.public_key_b64(), s.public_key_b64());
        let fp = key_fingerprint(&s.public_key_b64());
        assert_eq!(fp.len(), 19);
        assert_eq!(fp.matches('-').count(), 3);
        let mut bad = s.to_jwk();
        bad["x"] = generate_signing_key().unwrap().to_jwk()["x"].clone();
        assert!(Signer::from_jwk(&bad).is_err());
    }
}
