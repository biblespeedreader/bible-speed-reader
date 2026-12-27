//! Signed download lists: an Ed25519 signature over a `SHA256SUMS` file, in a form anyone can check
//! with plain OpenSSL (no Bible Speed Reader tools needed):
//!
//! ```text
//! openssl pkeyutl -verify -pubin -inkey publisher.pem -rawin -in SHA256SUMS -sigfile SHA256SUMS.sig
//! ```
//!
//! The signature is over the file's exact bytes. To keep this from ever being used to sign
//! something else with the publisher key (such as a package's signed message, which starts
//! "BSR1-SIGNATURE"), only text in `sha256sum` format can be signed: every line is 64 lowercase hex
//! digits, two spaces and a file name.

use base64::prelude::*;
use ed25519_dalek::{Signature, Signer as _, Verifier as _, VerifyingKey};

use crate::package::{Error, Signer};

/// DER prefix of an Ed25519 SubjectPublicKeyInfo (RFC 8410); the 32-byte key follows.
const ED25519_SPKI_PREFIX: [u8; 12] = [0x30, 0x2a, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x03, 0x21, 0x00];

/// Is this a `sha256sum` listing (and nothing else)?
pub fn is_checksum_list(text: &[u8]) -> bool {
    let Ok(s) = std::str::from_utf8(text) else { return false };
    if !s.ends_with('\n') {
        return false;
    }
    let lines: Vec<&str> = s.lines().collect();
    !lines.is_empty()
        && lines.iter().all(|l| {
            let (hash, rest) = l.split_at_checked(64).unwrap_or(("", ""));
            hash.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
                && hash.len() == 64
                && rest.strip_prefix("  ").is_some_and(|name| !name.is_empty() && !name.chars().any(char::is_control))
        })
}

/// Sign a `SHA256SUMS` file: the 64-byte raw Ed25519 signature.
pub fn sign_checksum_list(signer: &Signer, text: &[u8]) -> Result<[u8; 64], Error> {
    if !is_checksum_list(text) {
        return Err(Error::Format("not a SHA256SUMS listing (64 hex digits, two spaces, a file name on every line)".into()));
    }
    Ok(signer.signing_key().sign(text).to_bytes())
}

/// Check a `SHA256SUMS` signature against a base64 public key.
pub fn verify_checksum_list(text: &[u8], sig: &[u8], public_key_b64: &str) -> bool {
    let Ok(raw) = BASE64_STANDARD.decode(public_key_b64) else { return false };
    let Ok(raw): Result<[u8; 32], _> = raw.try_into() else { return false };
    let (Ok(key), Ok(sig)) = (VerifyingKey::from_bytes(&raw), Signature::from_slice(sig)) else { return false };
    is_checksum_list(text) && key.verify(text, &sig).is_ok()
}

/// The public key as PEM, for `openssl pkeyutl -verify -pubin -inkey`.
pub fn public_key_pem(public_key_b64: &str) -> Result<String, Error> {
    let raw = BASE64_STANDARD.decode(public_key_b64).ok().filter(|r| r.len() == 32).ok_or_else(|| Error::Key("bad public key".into()))?;
    let mut der = ED25519_SPKI_PREFIX.to_vec();
    der.extend_from_slice(&raw);
    Ok(format!("-----BEGIN PUBLIC KEY-----\n{}\n-----END PUBLIC KEY-----\n", BASE64_STANDARD.encode(der)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::package::generate_signing_key;

    const SUMS: &[u8] = b"ee986026a5bda67507bfced70dc1e3d7b1252956bf05f286c8e8a60d7a2ca7d1  bible-speed-reader-0.3.5-arm64.apk\nb38c3fec1e03f8d21be0d26c6e45337cb754b1328a08dae421a96e43212d4198  bible-speed-reader-0.3.5-windows-x64.zip\n";

    /// A download list or its signature, damaged at random: never a panic, and never accepted.
    #[test]
    fn randomly_damaged_lists_and_signatures_never_verify() {
        let k = generate_signing_key().unwrap();
        let pk = k.public_key_b64();
        let sig = sign_checksum_list(&k, SUMS).unwrap();
        let mut seed = 0x9e37_79b9_7f4a_7c15u64;
        let mut rnd = move |n: usize| { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; (seed % n.max(1) as u64) as usize };
        for i in 0..3000 {
            let (mut text, mut s) = (SUMS.to_vec(), sig.to_vec());
            let target = if rnd(2) == 0 { &mut text } else { &mut s };
            match rnd(4) {
                0 => { let at = rnd(target.len()); target[at] ^= 1 << rnd(8); }
                1 => target.truncate(rnd(target.len())),
                2 => *target = (0..rnd(512)).map(|_| rnd(256) as u8).collect(),
                _ => target.extend((0..1 + rnd(16)).map(|_| rnd(256) as u8)),
            }
            let ok = std::panic::catch_unwind(|| verify_checksum_list(&text, &s, &pk)).unwrap_or_else(|_| panic!("case {i}: panicked"));
            if ok { assert!(text == SUMS && s == sig[..], "case {i}: a changed list verified"); }
        }
    }

    #[test]
    fn signs_and_verifies_only_checksum_lists() {
        let k = generate_signing_key().unwrap();
        let sig = sign_checksum_list(&k, SUMS).unwrap();
        assert!(verify_checksum_list(SUMS, &sig, &k.public_key_b64()));
        let mut changed = SUMS.to_vec();
        changed[0] = b'f';
        assert!(!verify_checksum_list(&changed, &sig, &k.public_key_b64()));
        let other = generate_signing_key().unwrap();
        assert!(!verify_checksum_list(SUMS, &sig, &other.public_key_b64()));
        for bad in [&b"BSR1-SIGNATURE\n{}\nabc"[..], b"", b"not hex  x\n", b"ee98  short\n",
                    &SUMS[..SUMS.len() - 1], b"ee986026a5bda67507bfced70dc1e3d7b1252956bf05f286c8e8a60d7a2ca7d1 one-space\n",
                    b"EE986026A5BDA67507BFCED70DC1E3D7B1252956BF05F286C8E8A60D7A2CA7D1  upper\n"] {
            assert!(sign_checksum_list(&k, bad).is_err(), "{:?}", String::from_utf8_lossy(bad));
        }
    }

    #[test]
    fn pem_has_the_rfc8410_shape() {
        let pem = public_key_pem("5qKccUHyrvQCmDfC3zAg1UjfTMLudWmr/t1iGChrStA=").unwrap();
        assert!(pem.starts_with("-----BEGIN PUBLIC KEY-----\nMCowBQYDK2VwAyEA"), "{pem}");
    }
}
