//! Add-ons: Bibles (`.bsr`) and voices (`.bsv`) the reader adds from a file, for example one
//! received from another phone. The International "Lite" app ships with no voices, so this is how
//! its voices arrive. The full app can add the international voices the same way.
//!
//! A file comes over in pieces (`begin`, `chunk`, `finish`), so a 100 MB voice pack never has to
//! sit in memory on a small phone. Nothing is kept unless it checks out:
//!   - a voice pack: every file must be one of the app's own voices with the SHA-256 written in
//!     the app's voice list (`bsr_core::voicepack`);
//!   - a Bible: it must be signed by a publisher this app trusts.
//!
//! Kept files live in the app's private storage (`addons/voices`, `addons/bibles`) exactly as they
//! arrived, so they can be shared on unchanged.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use bsr_core::{unpack, TrustedKey, Verification};
use serde_json::{json, Value};

use crate::voices::Voices;

/// The biggest file accepted (the English voices are about 100 MB).
const MAX_SIZE: u64 = 400 * 1024 * 1024;
/// The biggest Bible accepted (they're 1 to 2 MB).
const MAX_BIBLE: u64 = 40 * 1024 * 1024;

pub struct Addons {
    dir: PathBuf,
    next: AtomicU64,
    incoming: Mutex<HashMap<u64, (File, u64)>>,
}

fn io(e: impl std::fmt::Display) -> String {
    format!("Couldn't save the file: {e}")
}

/// Added files are plain names like `svd.bsr` or `fa_IR-amir-medium.bsv`, never paths.
pub fn valid_name(name: &str, ext: &str) -> bool {
    name.ends_with(ext)
        && name.len() <= 100
        && !name.starts_with('.')
        && !name.contains("..")
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

impl Addons {
    pub fn new(dir: PathBuf) -> Self {
        Addons { dir, next: AtomicU64::new(1), incoming: Mutex::default() }
    }

    fn voices_dir(&self) -> PathBuf {
        self.dir.join("voices")
    }

    fn bibles_dir(&self) -> PathBuf {
        self.dir.join("bibles")
    }

    fn part(&self, token: u64) -> PathBuf {
        self.dir.join("incoming").join(format!("{token}.part"))
    }

    /// Use the voice packs added before (at start-up).
    pub fn load_voices(&self, voices: &Voices) {
        for p in self.files(&self.voices_dir(), ".bsv") {
            if let Err(e) = voices.add_pack(&p) {
                eprintln!("voice pack {}: {e}", p.display());
            }
        }
    }

    fn files(&self, dir: &Path, ext: &str) -> Vec<PathBuf> {
        let mut v: Vec<PathBuf> = fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path())
            .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| valid_name(n, ext)))
            .collect();
        v.sort();
        v
    }

    /// Start receiving a file: a token for `chunk` and `finish`.
    pub fn begin(&self) -> Result<u64, String> {
        let token = self.next.fetch_add(1, Ordering::Relaxed);
        let part = self.part(token);
        fs::create_dir_all(part.parent().unwrap()).map_err(io)?;
        let f = File::create(&part).map_err(io)?;
        self.incoming.lock().unwrap().insert(token, (f, 0));
        Ok(token)
    }

    pub fn chunk(&self, token: u64, bytes: &[u8]) -> Result<(), String> {
        let mut map = self.incoming.lock().unwrap();
        let (f, size) = map.get_mut(&token).ok_or("That file transfer has ended.")?;
        *size += bytes.len() as u64;
        if *size > MAX_SIZE {
            drop(map);
            self.cancel(token);
            return Err("That file is too big to be a Bible or a voice.".into());
        }
        f.write_all(bytes).map_err(io)
    }

    pub fn cancel(&self, token: u64) {
        self.incoming.lock().unwrap().remove(&token);
        fs::remove_file(self.part(token)).ok();
    }

    /// Check the received file and keep it if it's a voice pack or a trusted Bible.
    pub fn finish(&self, token: u64, voices: &Voices, trusted: &[TrustedKey]) -> Result<Value, String> {
        let (f, size) = self.incoming.lock().unwrap().remove(&token).ok_or("That file transfer has ended.")?;
        f.sync_all().map_err(io)?;
        drop(f);
        let part = self.part(token);
        let result = self.check_and_keep(&part, size, voices, trusted);
        fs::remove_file(&part).ok();
        result
    }

    fn check_and_keep(&self, part: &Path, size: u64, voices: &Voices, trusted: &[TrustedKey]) -> Result<Value, String> {
        let mut magic = [0u8; 4];
        File::open(part).and_then(|mut f| f.read_exact(&mut magic)).map_err(|_| "That file is empty or unreadable.".to_string())?;
        match &magic {
            bsr_core::voicepack::MAGIC => {
                let mut r = BufReader::new(File::open(part).map_err(io)?);
                let h = bsr_core::voicepack::verify(&mut r, &voices.pins()).map_err(|e| e.to_string())?;
                // Named after its first file, so the same voice added twice replaces itself.
                let stem = h.files[0].name.trim_end_matches(".json").trim_end_matches(".onnx").trim_end_matches(".kvx");
                let name = format!("{stem}.bsv");
                if !valid_name(&name, ".bsv") {
                    return Err("That voice pack has a strange name.".into());
                }
                let dest = self.voices_dir().join(&name);
                fs::create_dir_all(self.voices_dir()).map_err(io)?;
                voices.remove_pack(&dest);
                fs::rename(part, &dest).map_err(io)?;
                voices.add_pack(&dest)?;
                Ok(json!({ "kind": "voice", "file": name, "title": h.title, "lang": h.lang, "size": size }))
            }
            b"BSR1" => {
                if size > MAX_BIBLE {
                    return Err("That file is too big to be a Bible.".into());
                }
                let bytes = fs::read(part).map_err(io)?;
                let u = unpack(&bytes, None, trusted).map_err(|e| match e.code() {
                    "passphrase" => "This Bible is locked with a passphrase. Open it with \"Open a file\" instead.".to_string(),
                    _ => e.to_string(),
                })?;
                if !matches!(u.verification, Verification::Trusted { .. }) {
                    return Err("This Bible isn't signed by a publisher this app trusts, so it wasn't added. You can still look at it with \"Open a file\".".into());
                }
                let id = u.meta["id"].as_str().unwrap_or_default();
                let name = format!("{id}.bsr");
                if !valid_name(&name, ".bsr") || name.bytes().any(|b| b.is_ascii_uppercase()) {
                    return Err("That Bible has a strange name.".into());
                }
                fs::create_dir_all(self.bibles_dir()).map_err(io)?;
                fs::rename(part, self.bibles_dir().join(&name)).map_err(io)?;
                Ok(json!({ "kind": "bible", "file": name, "title": u.meta["name"], "lang": u.meta["lang"], "size": size }))
            }
            _ => Err("That isn't a Bible (.bsr) or a voice (.bsv) for this app.".into()),
        }
    }

    /// Add a file that's already on this computer (a language pack an installer left next to the
    /// app): copied in, then checked exactly like a file sent from the page.
    pub fn add_path(&self, src: &Path, voices: &Voices, trusted: &[TrustedKey]) -> Result<Value, String> {
        let size = fs::metadata(src).map_err(|e| format!("Couldn't read {}: {e}", src.display()))?.len();
        if size > MAX_SIZE {
            return Err("That file is too big to be a Bible or a voice.".into());
        }
        let token = self.next.fetch_add(1, Ordering::Relaxed);
        let part = self.part(token);
        fs::create_dir_all(part.parent().unwrap()).map_err(io)?;
        fs::copy(src, &part).map_err(io)?;
        let result = self.check_and_keep(&part, size, voices, trusted);
        fs::remove_file(&part).ok();
        result
    }

    /// What has been added: `{bibles: [{file, id, name, abbr, lang, dir, size}], voices: [{file, title, lang, size}]}`.
    pub fn list(&self) -> Value {
        let size = |p: &Path| fs::metadata(p).map(|m| m.len()).unwrap_or(0);
        let bibles: Vec<Value> = self.files(&self.bibles_dir(), ".bsr").iter().filter_map(|p| {
            let bytes = fs::read(p).ok()?;
            let (h, _) = bsr_core::read_header(&bytes).ok()?;
            let m = &h["meta"];
            Some(json!({ "file": p.file_name()?.to_str()?, "id": m["id"], "name": m["name"], "abbr": m["abbr"], "lang": m["lang"], "dir": m["dir"], "size": bytes.len() }))
        }).collect();
        let voices: Vec<Value> = self.files(&self.voices_dir(), ".bsv").iter().filter_map(|p| {
            let (h, _) = bsr_core::voicepack::read_header(&mut BufReader::new(File::open(p).ok()?)).ok()?;
            Some(json!({ "file": p.file_name()?.to_str()?, "title": h.title, "lang": h.lang, "size": size(p) }))
        }).collect();
        json!({ "bibles": bibles, "voices": voices })
    }

    /// The path of an added file (`kind` "bible" or "voice"), if it's there.
    pub fn path(&self, kind: &str, file: &str) -> Option<PathBuf> {
        let (dir, ext) = match kind {
            "bible" => (self.bibles_dir(), ".bsr"),
            "voice" => (self.voices_dir(), ".bsv"),
            _ => return None,
        };
        let p = dir.join(file);
        (valid_name(file, ext) && p.is_file()).then_some(p)
    }

    pub fn remove(&self, kind: &str, file: &str, voices: &Voices) -> Result<(), String> {
        let p = self.path(kind, file).ok_or("That isn't there any more.")?;
        if kind == "voice" {
            voices.remove_pack(&p);
        }
        fs::remove_file(&p).map_err(|e| format!("Couldn't remove it: {e}"))
    }
}

/// A language pack waiting in a folder: `{path, kind, file, title, lang, size, id?, files?}`
/// (only the header is read). None if it isn't a Bible or voice pack.
pub fn describe(path: &Path) -> Option<Value> {
    let name = path.file_name()?.to_str()?;
    let size = fs::metadata(path).ok()?.len();
    let p = path.to_string_lossy();
    if name.ends_with(".bsv") {
        let (h, _) = bsr_core::voicepack::read_header(&mut BufReader::new(File::open(path).ok()?)).ok()?;
        let files: Vec<&str> = h.files.iter().map(|f| f.name.as_str()).collect();
        return Some(json!({ "path": p, "kind": "voice", "file": name, "title": h.title, "lang": h.lang, "size": size, "files": files }));
    }
    if name.ends_with(".bsr") && size <= MAX_BIBLE {
        let bytes = fs::read(path).ok()?;
        let (h, _) = bsr_core::read_header(&bytes).ok()?;
        let m = &h["meta"];
        return Some(json!({ "path": p, "kind": "bible", "file": name, "id": m["id"], "title": m["name"], "abbr": m["abbr"], "lang": m["lang"], "size": size }));
    }
    None
}

/// Every pack in these folders and their sub-folders (one level: "Language packs/Arabic/…").
pub fn packs_in(dirs: &[PathBuf]) -> Vec<Value> {
    let mut out = Vec::new();
    for d in dirs {
        let mut paths: Vec<PathBuf> = Vec::new();
        for e in fs::read_dir(d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                paths.extend(fs::read_dir(&p).into_iter().flatten().flatten().map(|e| e.path()));
            } else {
                paths.push(p);
            }
        }
        paths.sort();
        out.extend(paths.iter().filter(|p| p.is_file()).filter_map(|p| describe(p)));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("bsr-addons-{name}-{}", std::process::id()));
        fs::remove_dir_all(&d).ok();
        d
    }

    fn send(a: &Addons, bytes: &[u8]) -> u64 {
        let t = a.begin().unwrap();
        for c in bytes.chunks(7) {
            a.chunk(t, c).unwrap();
        }
        t
    }

    #[test]
    fn names_are_plain() {
        for ok in ["svd.bsr", "kor1910.bsr", "my_text-2.bsr"] {
            assert!(valid_name(ok, ".bsr"), "{ok}");
        }
        for bad in ["../x.bsr", "/x.bsr", ".bsr", "a..b.bsr", "x/y.bsr", "x\\y.bsr", "x.bsv", "a b.bsr"] {
            assert!(!valid_name(bad, ".bsr"), "{bad}");
        }
    }

    #[test]
    fn refuses_strangers_and_changed_voices() {
        let a = Addons::new(temp("refuse"));
        let v = Voices::new(std::env::temp_dir(), vec![], None);
        let t = send(&a, b"hello, not a pack");
        assert!(a.finish(t, &v, &[]).unwrap_err().contains("isn't a Bible"));
        // A voice pack whose file isn't one of the app's voices.
        let mut fake = Vec::new();
        let pins = HashMap::from([("x.onnx".to_string(), bsr_core::voicepack::sha256_hex(b"data"))]);
        bsr_core::voicepack::write(&mut fake, "X", "ar", &[("x.onnx", b"data")], &pins).unwrap();
        let t = send(&a, &fake);
        assert!(a.finish(t, &v, &[]).unwrap_err().contains("isn't one of this app's voices"));
        assert!(a.list()["voices"].as_array().unwrap().is_empty());
        // Nothing is left behind.
        assert_eq!(fs::read_dir(a.dir.join("incoming")).unwrap().count(), 0);
        fs::remove_dir_all(&a.dir).ok();
    }

    #[test]
    fn keeps_a_real_voice_pack_and_shares_it_as_it_came() {
        // The real Arabic voice files (models/piper) if this machine has them.
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../models/piper");
        let (m, c) = ("ar_JO-clartts-medium.onnx", "ar_JO-clartts-medium.onnx.json");
        let (Ok(model), Ok(config)) = (fs::read(root.join(m)), fs::read(root.join(c))) else {
            eprintln!("skipped: no models/piper");
            return;
        };
        let lite = Voices::new(std::env::temp_dir(), vec![], None);
        let mut pack = Vec::new();
        bsr_core::voicepack::write(&mut pack, "Arabic voice", "ar", &[(m, &model), (c, &config)], &lite.pins()).unwrap();
        let a = Addons::new(temp("keep"));
        let t = a.begin().unwrap();
        for ch in pack.chunks(8 << 20) {
            a.chunk(t, ch).unwrap();
        }
        let r = a.finish(t, &lite, &[]).unwrap();
        assert_eq!(r["kind"], "voice");
        assert_eq!(r["file"], "ar_JO-clartts-medium.bsv");
        assert!(lite.speaks("ar"));
        let kept = a.path("voice", "ar_JO-clartts-medium.bsv").unwrap();
        assert_eq!(fs::read(&kept).unwrap(), pack);
        // A fresh start finds it again.
        let again = Voices::new(std::env::temp_dir(), vec![], None);
        a.load_voices(&again);
        assert!(again.speaks("ar"));
        assert_eq!(a.list()["voices"][0]["lang"], "ar");
        a.remove("voice", "ar_JO-clartts-medium.bsv", &lite).unwrap();
        assert!(!lite.speaks("ar"));
        fs::remove_dir_all(&a.dir).ok();
    }

    #[test]
    fn language_packs_beside_the_app_and_slim_down_export() {
        // Slim down writes a voice the app has as a pack; a "Language packs" folder with that
        // pack is found, described, and added like a file sent from the page.
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../models/piper");
        let (m, c) = ("ar_JO-clartts-medium.onnx", "ar_JO-clartts-medium.onnx.json");
        let (Ok(model), Ok(config)) = (fs::read(root.join(m)), fs::read(root.join(c))) else {
            eprintln!("skipped: no models/piper");
            return;
        };
        let full = Voices::new(std::env::temp_dir(), vec![], None);
        let mut pack = Vec::new();
        bsr_core::voicepack::write(&mut pack, "Arabic voice", "ar", &[(m, &model), (c, &config)], &full.pins()).unwrap();
        let src = temp("full");
        let a = Addons::new(src.join("addons"));
        a.finish(send(&a, &pack), &full, &[]).unwrap();
        a.load_voices(&full);

        // Export (Full International → files for Lite).
        let out = src.join("Language packs").join("Arabic");
        fs::create_dir_all(&out).unwrap();
        let files = full.export_packs("ar", &out).unwrap();
        assert_eq!(files.len(), 1, "one Arabic voice");
        assert!(full.export_packs("xx", &out).unwrap().is_empty());
        fs::write(src.join("Language packs").join("notes.txt"), b"not a pack").unwrap();

        // Found beside the app (one folder down), described from its header only.
        let found = packs_in(&[src.join("Language packs")]);
        assert_eq!(found.len(), 1);
        assert_eq!((found[0]["kind"].as_str(), found[0]["lang"].as_str()), (Some("voice"), Some("ar")));
        assert_eq!(found[0]["files"], json!([m, c]));

        // Added to a Lite app that has no voices.
        let lite = Voices::new(std::env::temp_dir(), vec![], None);
        assert!(!lite.speaks("ar"));
        let b = Addons::new(temp("lite"));
        let r = b.add_path(Path::new(found[0]["path"].as_str().unwrap()), &lite, &[]).unwrap();
        assert_eq!(r["kind"], "voice");
        assert!(lite.speaks("ar"));
        assert!(lite.has_all(found[0]["files"].as_array().unwrap()));
        // Something that isn't a pack is refused.
        assert!(b.add_path(&src.join("Language packs").join("notes.txt"), &lite, &[]).is_err());
        fs::remove_dir_all(&src).ok();
        fs::remove_dir_all(&b.dir).ok();
    }
}
