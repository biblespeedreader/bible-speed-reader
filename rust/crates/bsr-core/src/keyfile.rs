//! Publisher signing keys at rest.
//!
//! A key file (`*.bsrkey`) holds the Ed25519 private key encrypted with a passphrase:
//! Argon2id (256 MiB, 3 passes) → AES-256-GCM. The public key is stored in the clear so its
//! fingerprint can be checked without the passphrase, and it is bound into the ciphertext as
//! associated data, so swapping it for another key makes decryption fail.
//!
//! A *paper key* is the 32-byte private seed plus a 2-byte checksum in Crockford base32, grouped
//! for hand copying (e.g. `7Q4M-…`), for an offline backup that survives lost USB drives.

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::Aes256Gcm;
use argon2::{Algorithm, Argon2, Params, Version};
use base64::prelude::*;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use unicode_normalization::UnicodeNormalization;
use zeroize::{Zeroize, Zeroizing};

use crate::package::{key_fingerprint, Error, Signer};

pub const FORMAT: &str = "bsr-key-1";
/// Argon2id cost for new key files (OWASP-strength; ~1 s on a laptop).
pub const M_KIB: u32 = 256 * 1024;
pub const T_COST: u32 = 3;
pub const P_COST: u32 = 1;
/// Upper bounds accepted when *reading* a key file, so a crafted file can't exhaust memory/CPU.
const MAX_M_KIB: u32 = 2 * 1024 * 1024;
const MAX_T_COST: u32 = 20;

/// Minimum passphrase strength we enforce: 16+ characters (a 5–6 word diceware phrase).
pub fn check_passphrase(p: &str) -> Result<(), Error> {
    if p.chars().count() < 16 {
        return Err(Error::Key("Use a passphrase of at least 16 characters (e.g. six random words).".into()));
    }
    Ok(())
}

fn kdf(passphrase: &str, salt: &[u8], m: u32, t: u32, p: u32) -> Result<Zeroizing<[u8; 32]>, Error> {
    let params = Params::new(m, t, p, Some(32)).map_err(|e| Error::Key(format!("bad key-file parameters: {e}")))?;
    let normalized = Zeroizing::new(passphrase.nfc().collect::<String>());
    let mut out = Zeroizing::new([0u8; 32]);
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(normalized.as_bytes(), salt, out.as_mut())
        .map_err(|e| Error::Key(format!("key derivation failed: {e}")))?;
    Ok(out)
}

fn aad(public_key_b64: &str) -> Vec<u8> {
    format!("{FORMAT}\n{public_key_b64}").into_bytes()
}

/// Encrypt a signer into a key file (JSON). `costs` overrides Argon2 (m KiB, t, p) — tests only.
pub fn seal(signer: &Signer, passphrase: &str, name: &str, costs: Option<(u32, u32, u32)>) -> Result<Value, Error> {
    let (m, t, p) = costs.unwrap_or((M_KIB, T_COST, P_COST));
    let mut salt = [0u8; 16];
    let mut nonce = [0u8; 12];
    getrandom::fill(&mut salt).and_then(|_| getrandom::fill(&mut nonce)).map_err(|e| Error::Key(e.to_string()))?;
    let key = kdf(passphrase, &salt, m, t, p)?;
    let public_key = signer.public_key_b64();
    let seed = Zeroizing::new(signer.seed());
    let ct = Aes256Gcm::new_from_slice(key.as_ref())
        .expect("32-byte key")
        .encrypt(&nonce.into(), Payload { msg: seed.as_ref(), aad: &aad(&public_key) })
        .map_err(|_| Error::Key("encryption failed".into()))?;
    Ok(json!({
        "format": FORMAT,
        "name": name,
        "publicKey": public_key,
        "fingerprint": key_fingerprint(&public_key),
        "kdf": { "alg": "argon2id", "mKiB": m, "t": t, "p": p, "salt": BASE64_STANDARD.encode(salt) },
        "cipher": { "alg": "AES-256-GCM", "nonce": BASE64_STANDARD.encode(nonce) },
        "ciphertext": BASE64_STANDARD.encode(ct),
    }))
}

/// Public key (base64) of a key file, without needing the passphrase.
pub fn public_key(file: &Value) -> Result<String, Error> {
    if file["format"] != FORMAT {
        return Err(Error::Key("not a Bible Speed Reader key file".into()));
    }
    file["publicKey"].as_str().map(str::to_string).ok_or_else(|| Error::Key("key file has no public key".into()))
}

/// Decrypt a key file.
pub fn open(file: &Value, passphrase: &str) -> Result<Signer, Error> {
    let public_key = public_key(file)?;
    let k = &file["kdf"];
    let num = |v: &Value| v.as_u64().and_then(|n| u32::try_from(n).ok());
    let (m, t, p) = match (num(&k["mKiB"]), num(&k["t"]), num(&k["p"])) {
        (Some(m), Some(t), Some(p)) if k["alg"] == "argon2id" && m <= MAX_M_KIB && t <= MAX_T_COST && (1..=8).contains(&p) => (m, t, p),
        _ => return Err(Error::Key("key file uses unsupported or unsafe parameters".into())),
    };
    let b64 = |v: &Value| v.as_str().and_then(|s| BASE64_STANDARD.decode(s).ok()).ok_or_else(|| Error::Key("damaged key file".into()));
    let salt = b64(&k["salt"])?;
    let nonce: [u8; 12] = b64(&file["cipher"]["nonce"])?.try_into().map_err(|_| Error::Key("damaged key file".into()))?;
    let key = kdf(passphrase, &salt, m, t, p)?;
    let mut seed = Aes256Gcm::new_from_slice(key.as_ref())
        .expect("32-byte key")
        .decrypt(&nonce.into(), Payload { msg: &b64(&file["ciphertext"])?, aad: &aad(&public_key) })
        .map_err(|_| Error::Passphrase("Wrong passphrase, or the key file was altered.".into()))?;
    let signer = Signer::from_seed(&seed);
    seed.zeroize();
    let signer = signer?;
    if signer.public_key_b64() != public_key {
        return Err(Error::Key("key file is inconsistent".into()));
    }
    Ok(signer)
}

// ---------- paper keys ----------

const CROCKFORD: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// Printable backup of the private seed: base32(seed ‖ sha256(seed)[..2]), groups of 5.
pub fn paper_key(signer: &Signer) -> Zeroizing<String> {
    let seed = Zeroizing::new(signer.seed());
    let mut data = Zeroizing::new(seed.to_vec());
    data.extend_from_slice(&Sha256::digest(seed.as_ref())[..2]);
    let mut bits: u64 = 0;
    let mut n = 0;
    let mut chars = Zeroizing::new(String::new());
    for &b in data.iter() {
        bits = (bits << 8) | b as u64;
        n += 8;
        while n >= 5 {
            n -= 5;
            chars.push(CROCKFORD[((bits >> n) & 31) as usize] as char);
        }
    }
    if n > 0 {
        chars.push(CROCKFORD[((bits << (5 - n)) & 31) as usize] as char);
    }
    bits.zeroize();
    let grouped: Vec<String> = chars.as_bytes().chunks(5).map(|c| String::from_utf8_lossy(c).into_owned()).collect();
    Zeroizing::new(grouped.join("-"))
}

/// Restore a signer from a paper key. Tolerates spaces/dashes, lower case, and O/I/L typos.
pub fn from_paper_key(text: &str) -> Result<Signer, Error> {
    let mut bits: u64 = 0;
    let mut n = 0;
    let mut out = Zeroizing::new(Vec::with_capacity(34));
    for c in text.chars().filter(|c| !c.is_whitespace() && *c != '-') {
        let c = match c.to_ascii_uppercase() { 'O' => '0', 'I' | 'L' => '1', c => c };
        let v = CROCKFORD.iter().position(|&x| x as char == c).ok_or_else(|| Error::Key(format!("'{c}' is not a paper-key character")))?;
        bits = (bits << 5) | v as u64;
        n += 5;
        if n >= 8 {
            n -= 8;
            out.push((bits >> n) as u8);
        }
    }
    bits.zeroize();
    if out.len() != 34 {
        return Err(Error::Key("paper key has the wrong length".into()));
    }
    if Sha256::digest(&out[..32])[..2] != out[32..] {
        return Err(Error::Key("paper key checksum doesn't match — check for a mistyped character".into()));
    }
    Signer::from_seed(&out[..32])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generate_signing_key;

    const FAST: Option<(u32, u32, u32)> = Some((8 * 1024, 1, 1));

    #[test]
    fn seal_open_round_trip() {
        let s = generate_signing_key().unwrap();
        let f = seal(&s, "correct horse battery staple", "Test", FAST).unwrap();
        assert_eq!(public_key(&f).unwrap(), s.public_key_b64());
        assert_eq!(f["fingerprint"], key_fingerprint(&s.public_key_b64()));
        let text = f.to_string();
        assert!(!text.contains(&BASE64_STANDARD.encode(s.seed())), "seed must not appear in clear");
        assert_eq!(open(&f, "correct horse battery staple").unwrap().public_key_b64(), s.public_key_b64());
        assert_eq!(open(&f, "wrong passphrase here!!").unwrap_err().code(), "passphrase");
        // NFC normalisation: the same passphrase typed in decomposed form still works.
        let f2 = seal(&s, "pässphrase für den Schlüssel", "T", FAST).unwrap();
        assert!(open(&f2, &"pässphrase für den Schlüssel".nfd().collect::<String>()).is_ok());
    }

    #[test]
    fn swapped_public_key_or_hostile_params_are_rejected() {
        let s = generate_signing_key().unwrap();
        let mut f = seal(&s, "correct horse battery staple", "Test", FAST).unwrap();
        let other = generate_signing_key().unwrap();
        let mut swapped = f.clone();
        swapped["publicKey"] = json!(other.public_key_b64());
        assert!(open(&swapped, "correct horse battery staple").is_err());
        f["kdf"]["mKiB"] = json!(64u64 * 1024 * 1024);
        assert!(open(&f, "correct horse battery staple").unwrap_err().to_string().contains("unsafe"));
    }

    #[test]
    fn paper_key_round_trip_and_typos() {
        let s = generate_signing_key().unwrap();
        let p = paper_key(&s);
        assert_eq!(p.replace('-', "").len(), 55);
        assert_eq!(from_paper_key(&p).unwrap().public_key_b64(), s.public_key_b64());
        let sloppy = p.to_lowercase().replace('-', " ").replace('0', "o").replace('1', "l");
        assert_eq!(from_paper_key(&sloppy).unwrap().public_key_b64(), s.public_key_b64());
        let mut chars: Vec<char> = p.chars().collect();
        let i = chars.iter().position(|c| *c != '-').unwrap();
        chars[i] = if chars[i] == 'A' { 'B' } else { 'A' };
        assert!(from_paper_key(&chars.iter().collect::<String>()).unwrap_err().to_string().contains("checksum"));
    }

    #[test]
    fn passphrase_policy() {
        assert!(check_passphrase("short").is_err());
        assert!(check_passphrase("six random words make it ok").is_ok());
    }
}
