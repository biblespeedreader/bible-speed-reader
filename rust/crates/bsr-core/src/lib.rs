//! Bible Speed Reader core.
//!
//! Everything that decides whether text can be trusted lives here: the `.bsr` package format
//! (Ed25519 signatures, AES-256-GCM + PBKDF2 encryption, gzip), and the importers that turn
//! source texts into packages. It is byte-compatible with the original JavaScript implementation
//! (`app/js/package.js`), which the cross-compatibility tests check against real packages.

pub mod books;
pub mod canonical;
pub mod clean;
pub mod keyfile;
pub mod package;
pub mod sums;
pub mod usfm;
pub mod usfmtext;
pub mod voicepack;
pub mod vpl;

pub use package::{
    generate_signing_key, key_fingerprint, pack, read_header, trusted_keys_from_js, unpack, unpack_raw, Error,
    PackOptions, Signer, TrustedKey, Unpacked, UnpackedRaw, Verification,
};
