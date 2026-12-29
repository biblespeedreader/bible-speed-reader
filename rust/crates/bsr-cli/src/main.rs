//! `bsr` — package and key tools (replaces tools/*.js). See docs/SIGNING.md for the key ceremony.
//!
//!   bsr key new      --out FILE.bsrkey --name NAME        encrypted publisher key (prompts passphrase)
//!   bsr key info     FILE.bsrkey                          public key + fingerprint, no passphrase
//!   bsr key backup   FILE.bsrkey                          print the paper key (offline backup)
//!   bsr key restore  --out FILE.bsrkey --name NAME        rebuild a key file from a paper key
//!   bsr key check-paper FILE.bsrkey   (confirm a written paper key)
//!   bsr trust list|add|remove  [--file app/js/trusted-keys.js] [--key FILE.bsrkey --name NAME | FINGERPRINT]
//!   bsr import-vpl FILE --id ID --name NAME --license LICENSE --out FILE.json [...]
//!   bsr import-usfm DIR --lang LANG --out FILE.json [--skip "NEH 7,PSA 3"] [--drop-tag bdit]
//!                                                         verse text from unzipped USFM (keeps chapter openings);
//!                                                         writes {"content", "report"}: meta comes from tools/reimport.py
//!   bsr add-footnotes CONTENT.json --usfm DIR [--out FILE]   official footnotes from unzipped USFM
//!   bsr pack CONTENT.json --out FILE.bsr [--key KEY] [--encrypt] [--library]
//!   bsr resign IN.bsr|DIR --key KEY [--out OUT.bsr]       re-sign verified packages with a new key
//!   bsr verify FILE.bsr [--trusted app/js/trusted-keys.js]
//!   bsr sign-sums SHA256SUMS --key KEY [--force]          writes SHA256SUMS.sig (checkable with openssl)
//!   bsr verify-sums SHA256SUMS [--sig FILE] [--trusted app/js/trusted-keys.js]
//!   bsr voicepack VOICE|english --out FILE.bsv [--voices voices/voices.json] [--dir DIR]...
//!                                                         a voice pack for the app (checked against voices.json)
//!   bsr kvx voices/voices.json --voices voices-v1.0.bin --out kokoro.kvx   the built-in English voices
//!   bsr keygen ...                                        DEVELOPMENT ONLY: unencrypted key
//!
//! Passphrases are read from the terminal without echo. For automation only, BSR_KEY_PASSPHRASE
//! (key files) and BSR_PASSPHRASE (package encryption) are honoured — never pass secrets as
//! arguments, where they land in shell history and the process list.

use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::process::ExitCode;

use bsr_core::keyfile;
use bsr_core::package::{is_encrypted, PackOptions, Signer, TrustedKey};
use bsr_core::vpl::{import_vpl, ImportOptions};
use bsr_core::{generate_signing_key, key_fingerprint, pack, unpack, Verification};
use serde_json::{json, Value};

type Result<T> = std::result::Result<T, String>;

struct Args {
    positional: Vec<String>,
    opts: HashMap<String, String>,
    flags: Vec<String>,
}

impl Args {
    fn parse(raw: impl Iterator<Item = String>, flags: &[&str]) -> Result<Self> {
        let (mut positional, mut opts, mut seen) = (Vec::new(), HashMap::new(), Vec::new());
        let mut it = raw.peekable();
        while let Some(a) = it.next() {
            if let Some(name) = a.strip_prefix("--") {
                if flags.contains(&name) {
                    seen.push(name.to_string());
                } else {
                    let v = it.next().ok_or_else(|| format!("--{name} needs a value"))?;
                    opts.insert(name.to_string(), v);
                }
            } else {
                positional.push(a);
            }
        }
        Ok(Self { positional, opts, flags: seen })
    }
    fn get(&self, k: &str) -> Option<&str> { self.opts.get(k).map(String::as_str) }
    fn need(&self, k: &str) -> Result<&str> { self.get(k).ok_or_else(|| format!("missing --{k}")) }
    fn flag(&self, k: &str) -> bool { self.flags.iter().any(|f| f == k) }
    fn file(&self) -> Result<&str> { self.positional.first().map(String::as_str).ok_or_else(|| "missing input file".to_string()) }
}

fn read_json(path: &str) -> Result<Value> {
    let bytes = fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    serde_json::from_slice(&bytes).map_err(|e| format!("{path}: {e}"))
}

fn write_private(path: &str, data: &[u8]) -> Result<()> {
    use std::io::Write;
    let mut o = fs::OpenOptions::new();
    o.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
    o.open(path).and_then(|mut f| f.write_all(data)).map_err(|e| format!("{path}: {e}"))
}

fn trusted_from_js(path: &str) -> Result<Vec<TrustedKey>> {
    let js = fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    Ok(bsr_core::trusted_keys_from_js(&js))
}

fn passphrase(env: &str, prompt: &str) -> Result<String> {
    if let Ok(p) = std::env::var(env) {
        return Ok(p);
    }
    rpassword::prompt_password(prompt).map_err(|e| format!("can't read passphrase: {e}"))
}

fn new_passphrase() -> Result<String> {
    if let Ok(p) = std::env::var("BSR_KEY_PASSPHRASE") {
        keyfile::check_passphrase(&p).map_err(|e| e.to_string())?;
        return Ok(p);
    }
    let p = passphrase("BSR_KEY_PASSPHRASE", "New key passphrase (16+ characters, e.g. six random words): ")?;
    keyfile::check_passphrase(&p).map_err(|e| e.to_string())?;
    if passphrase("BSR_KEY_PASSPHRASE", "Repeat passphrase: ")? != p {
        return Err("passphrases don't match".into());
    }
    Ok(p)
}

/// Load a signing key: an encrypted `.bsrkey` (asks for its passphrase) or a legacy plain JWK.
fn load_signer(path: &str) -> Result<Signer> {
    let v = read_json(path)?;
    if v["format"] == keyfile::FORMAT {
        let fp = v["fingerprint"].as_str().unwrap_or("?").to_string();
        let p = passphrase("BSR_KEY_PASSPHRASE", &format!("Passphrase for key {fp}: "))?;
        return keyfile::open(&v, &p).map_err(|e| e.to_string());
    }
    eprintln!("warning: {path} is an UNENCRYPTED development key — never use it for releases");
    Signer::from_jwk(&v).map_err(|e| e.to_string())
}

fn write_new(path: &str, data: &[u8], force: bool) -> Result<()> {
    if Path::new(path).exists() && !force {
        return Err(format!("{path} already exists (use --force to replace it)"));
    }
    write_private(path, data)
}

fn key_cmd(sub: &str, a: &Args) -> Result<()> {
    match sub {
        "new" | "restore" => {
            let out = a.need("out")?;
            let name = a.need("name")?;
            let signer = if sub == "new" {
                generate_signing_key().map_err(|e| e.to_string())?
            } else {
                let p = rpassword::prompt_password("Paper key (input hidden): ").map_err(|e| e.to_string())?;
                keyfile::from_paper_key(&p).map_err(|e| e.to_string())?
            };
            let pass = new_passphrase()?;
            eprintln!("Encrypting (Argon2id, 256 MiB)…");
            let file = keyfile::seal(&signer, &pass, name, None).map_err(|e| e.to_string())?;
            write_new(out, format!("{file:#}\n").as_bytes(), a.flag("force"))?;
            let pk = signer.public_key_b64();
            println!("Key file:    {out}\nPublic key:  {pk}\nFingerprint: {}", key_fingerprint(&pk));
            println!("Next: `bsr key backup {out}` for the paper copy, then `bsr trust add --key {out} --name {:?}`.", name);
            Ok(())
        }
        "info" => {
            let v = read_json(a.file()?)?;
            let pk = keyfile::public_key(&v).map_err(|e| e.to_string())?;
            println!("Name:        {}\nPublic key:  {pk}\nFingerprint: {}\nEncryption:  argon2id m={}KiB t={} → AES-256-GCM",
                v["name"].as_str().unwrap_or(""), key_fingerprint(&pk), v["kdf"]["mKiB"], v["kdf"]["t"]);
            Ok(())
        }
        "check-paper" => {
            // Confirms a handwritten paper key restores THIS key. Needs no passphrase.
            let v = read_json(a.file()?)?;
            let pk = keyfile::public_key(&v).map_err(|e| e.to_string())?;
            let p = rpassword::prompt_password("Type the paper key from your copy (input hidden): ").map_err(|e| e.to_string())?;
            let signer = keyfile::from_paper_key(&p).map_err(|e| e.to_string())?;
            if signer.public_key_b64() != pk {
                return Err("that paper key is valid but belongs to a DIFFERENT key".into());
            }
            println!("Paper key OK: it restores {}", key_fingerprint(&pk));
            Ok(())
        }
        "backup" => {
            let signer = load_signer(a.file()?)?;
            let paper = keyfile::paper_key(&signer);
            println!("PAPER KEY for {} — anyone with this can sign as you. Write it down, store it offline,", key_fingerprint(&signer.public_key_b64()));
            println!("and clear this terminal afterwards.\n\n  {}\n", paper.as_str());
            Ok(())
        }
        _ => Err("usage: bsr key <new|info|backup|check-paper|restore>".into()),
    }
}

fn trust_cmd(sub: &str, a: &Args) -> Result<()> {
    let file = a.get("file").unwrap_or("app/js/trusted-keys.js");
    let src = fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))?;
    match sub {
        "list" => {
            for k in bsr_core::trusted_keys_from_js(&src) {
                println!("{}  {}", key_fingerprint(&k.public_key), k.name);
            }
            Ok(())
        }
        "add" => {
            let v = read_json(a.need("key")?)?;
            let pk = keyfile::public_key(&v).map_err(|e| e.to_string())?;
            let name = a.need("name")?;
            if src.contains(&pk) { return Err("that key is already trusted".into()); }
            let anchor = "export const TRUSTED_KEYS = [\n";
            if !src.contains(anchor) { return Err(format!("{file}: TRUSTED_KEYS list not found")); }
            let entry = format!("  {{ name: {}, publicKey: '{pk}' }},\n", json!(name));
            fs::write(file, src.replacen(anchor, &format!("{anchor}{entry}"), 1)).map_err(|e| e.to_string())?;
            println!("Trusted {} ({name}) in {file}", key_fingerprint(&pk));
            Ok(())
        }
        "remove" => {
            let fp = a.file()?.to_lowercase();
            let mut removed = 0;
            let kept: Vec<&str> = src.lines().filter(|l| {
                let hit = bsr_core::trusted_keys_from_js(l).first().is_some_and(|k| key_fingerprint(&k.public_key) == fp);
                if hit { removed += 1; }
                !hit
            }).collect();
            if removed == 0 { return Err(format!("no trusted key with fingerprint {fp}")); }
            fs::write(file, kept.join("\n") + "\n").map_err(|e| e.to_string())?;
            println!("Removed {fp} from {file}. Packages signed only by it will show as \"Unverified publisher\".");
            Ok(())
        }
        _ => Err("usage: bsr trust <list|add|remove>".into()),
    }
}

fn resign(a: &Args) -> Result<()> {
    let input = a.file()?;
    let signer = load_signer(a.need("key")?)?;
    let new_fp = key_fingerprint(&signer.public_key_b64());
    let files: Vec<(String, String)> = if Path::new(input).is_dir() {
        let mut v: Vec<_> = fs::read_dir(input).map_err(|e| e.to_string())?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|x| x == "bsr"))
            .map(|p| (p.display().to_string(), p.display().to_string()))
            .collect();
        v.sort();
        v
    } else {
        vec![(input.to_string(), a.need("out")?.to_string())]
    };
    for (inp, out) in files {
        let bytes = fs::read(&inp).map_err(|e| format!("{inp}: {e}"))?;
        if is_encrypted(&bytes).map_err(|e| e.to_string())? {
            return Err(format!("{inp} is encrypted; decrypt-and-resign isn't supported, re-pack it from source"));
        }
        // Only re-sign text whose current signature is valid: never launder a modified package.
        let u = unpack(&bytes, None, &[]).map_err(|e| format!("{inp}: {e}"))?;
        let old = match &u.verification { Verification::Trusted { fingerprint, .. } | Verification::Untrusted { fingerprint } => fingerprint.clone() };
        let packed = pack(&u.meta, &u.content, &signer, &PackOptions::default()).map_err(|e| e.to_string())?;
        fs::write(&out, packed).map_err(|e| format!("{out}: {e}"))?;
        println!("{out}: {old} → {new_fp}");
    }
    Ok(())
}

fn keygen(a: &Args) -> Result<()> {
    eprintln!("warning: `bsr keygen` writes an UNENCRYPTED key for development. Use `bsr key new` for real keys.");
    let out = a.get("out").unwrap_or("keys/publisher.private.jwk");
    if Path::new(out).exists() && !a.flag("force") {
        return Err(format!("{out} already exists (use --force to replace it)"));
    }
    let s = generate_signing_key().map_err(|e| e.to_string())?;
    write_private(out, format!("{:#}\n", s.to_jwk()).as_bytes())?;
    let pk = s.public_key_b64();
    println!("Private key: {out}  (keep secret, back it up)\nPublic key:  {pk}\nFingerprint: {}", key_fingerprint(&pk));
    if let Some(file) = a.get("trust") {
        let name = a.get("name").unwrap_or("Bible Speed Reader (development key)");
        let src = fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))?;
        let anchor = "export const TRUSTED_KEYS = [\n";
        if !src.contains(anchor) { return Err(format!("{file}: TRUSTED_KEYS list not found")); }
        let entry = format!("  {{ name: {}, publicKey: '{pk}' }},\n", json!(name));
        fs::write(file, src.replacen(anchor, &format!("{anchor}{entry}"), 1)).map_err(|e| e.to_string())?;
        println!("Added to {file}");
    }
    Ok(())
}

fn import(a: &Args) -> Result<()> {
    let file = a.file()?;
    let text = fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))?;
    let o = ImportOptions {
        id: a.need("id")?.into(), name: a.need("name")?.into(), license: a.need("license")?.into(),
        abbr: a.get("abbr").map(Into::into), lang: a.get("lang").unwrap_or("en").into(),
        dir: a.get("dir").unwrap_or("ltr").into(), source: a.get("source").map(Into::into),
        attribution: a.get("attribution").map(Into::into),
        tanakh_order: a.get("order") == Some("tanakh"), hebrew_names: a.get("names") == Some("he"),
        verbatim: a.flag("verbatim"), brace_notes: a.flag("brace-notes"), testament: a.get("testament").map(Into::into),
        ..Default::default()
    };
    let mut o = o;
    if let Some(t) = &o.testament {
        if t != "nt" && t != "ot" { return Err(format!("--testament {t}: use nt or ot")); }
    }
    // --usfm-names DIR: the Bible's own book names from its USFM files; --drop-usfm-tag TAG needs them.
    let usfm: Vec<String> = match a.get("usfm-names") {
        Some(dir) => {
            let mut paths: Vec<_> = fs::read_dir(dir).map_err(|e| format!("{dir}: {e}"))?
                .filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("usfm")))
                .collect();
            paths.sort();
            paths.iter().map(|p| fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))).collect::<Result<_>>()?
        }
        None => Vec::new(),
    };
    if a.get("usfm-names").is_some() { o.book_names = bsr_core::vpl::usfm_book_names(&usfm, a.get("name-tag")); }
    if let Some(tag) = a.get("drop-usfm-tag") {
        if a.get("usfm-names").is_none() { return Err("--drop-usfm-tag needs --usfm-names DIR".into()); }
        o.drop_pieces = bsr_core::vpl::usfm_tag_pieces(&usfm, tag);
    }
    let r = import_vpl(&text, &o);
    if !r.not_dropped.is_empty() {
        return Err(format!("{} marked piece(s) not found in their verse, nothing written:\n  {}", r.not_dropped.len(), r.not_dropped.iter().take(10).cloned().collect::<Vec<_>>().join("\n  ")));
    }
    if !r.unread.is_empty() {
        return Err(format!("{} verse line(s) couldn't be read, nothing written:\n  {}", r.unread.len(), r.unread.iter().take(10).cloned().collect::<Vec<_>>().join("\n  ")));
    }
    if !r.skipped_codes.is_empty() {
        eprintln!("skipped unknown book codes: {}", r.skipped_codes.iter().cloned().collect::<Vec<_>>().join(" "));
    }
    let out = a.need("out")?;
    fs::write(out, json!({"meta": r.meta, "content": r.content}).to_string()).map_err(|e| format!("{out}: {e}"))?;
    let books = r.content["books"].as_array().map_or(0, Vec::len);
    println!("{out}: {books} books, {} verses{}", r.verses,
        if r.empty_slots > 0 { format!(", {} empty verse slots", r.empty_slots) } else { String::new() });
    Ok(())
}

/// Verse text from a Bible's USFM files, with a report of everything that isn't a plain verse line.
fn import_usfm(a: &Args) -> Result<()> {
    let dir = a.file()?;
    let lang = a.need("lang")?;
    let skip: Vec<(String, usize)> = a.get("skip").unwrap_or("").split(',').filter(|x| !x.trim().is_empty())
        .map(|x| {
            let mut p = x.split_whitespace();
            let b = p.next().unwrap_or("").to_uppercase();
            let c = p.next().and_then(|c| c.parse().ok()).ok_or_else(|| format!("--skip: \"{x}\" is not BOOK CHAPTER"))?;
            Ok((b, c))
        }).collect::<Result<_>>()?;
    let mut paths: Vec<_> = fs::read_dir(dir).map_err(|e| format!("{dir}: {e}"))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("usfm") || x.eq_ignore_ascii_case("sfm")))
        .collect();
    paths.sort();
    let mut o = bsr_core::usfmtext::UsfmText::default();
    for p in &paths {
        let t = fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))?;
        bsr_core::usfmtext::read_book(&t, lang, &skip, a.get("drop-tag"), &mut o);
    }
    if o.books.is_empty() { return Err(format!("{dir}: no Bible books found")); }
    if !o.refused.is_empty() {
        return Err(format!("chapter or verse numbers above {} (no Bible has them): {:?}; nothing written",
            bsr_core::usfmtext::MAX_NUMBER, &o.refused[..o.refused.len().min(20)]));
    }
    let used: Vec<_> = o.skipped.iter().map(|(b, c, _)| (b.clone(), *c)).collect();
    let unused: Vec<_> = skip.iter().filter(|s| !used.contains(s)).collect();
    if !unused.is_empty() { return Err(format!("--skip: no opening text in {unused:?}; nothing written")); }
    let verses: usize = o.books.iter().flat_map(|(_, c)| c.iter().flatten()).filter(|v| !v.is_empty()).count();
    let content = json!({"books": o.books.iter().map(|(id, ch)| json!({"id": id, "chapters": ch})).collect::<Vec<_>>()});
    let report = json!({
        "opening": o.opening, "skipped": o.skipped, "dropped": o.dropped,
        "unknown_markers": o.unknown_markers,
        "unknown_books": o.unknown_books,
    });
    let out = a.need("out")?;
    fs::write(out, json!({"content": content, "report": report}).to_string()).map_err(|e| format!("{out}: {e}"))?;
    println!("{out}: {} books, {verses} verses; {} chapter opening(s) put in verse 1, {} skipped{}", o.books.len(),
        o.opening.len(), o.skipped.len(),
        if o.unknown_markers.is_empty() { String::new() } else { format!("; unknown markers kept as text: {:?}", o.unknown_markers) });
    if !o.unknown_books.is_empty() {
        println!("NOT imported (book ids the app doesn't know): {:?}", o.unknown_books);
    }
    Ok(())
}

/// Attach a translation's official footnotes (from its USFM edition) beside the verse text.
fn add_footnotes(a: &Args) -> Result<()> {
    let file = a.file()?;
    let mut data = read_json(file)?;
    let dir = a.need("usfm")?;
    let mut paths: Vec<_> = fs::read_dir(dir).map_err(|e| format!("{dir}: {e}"))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("usfm") || x.eq_ignore_ascii_case("sfm")))
        .collect();
    paths.sort();
    let mut notes = Vec::new();
    for p in &paths {
        let text = fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))?;
        notes.extend(bsr_core::usfm::footnotes(text.trim_start_matches('\u{feff}')));
    }
    let r = bsr_core::usfm::attach(&mut data["content"], &notes);
    const NOTE: &str = " Official footnotes are kept separately and shown in Book Mode.";
    if r.attached > 0 {
        if let Some(m) = data["meta"]["modifications"].as_str().filter(|m| !m.contains(NOTE.trim())) {
            data["meta"]["modifications"] = json!(format!("{m}{NOTE}"));
        }
    }
    let out = a.get("out").unwrap_or(file);
    fs::write(out, data.to_string()).map_err(|e| format!("{out}: {e}"))?;
    println!("{out}: {} footnotes attached from {} files ({} not placed: verse not in this text)", r.attached, paths.len(), r.unplaced);
    Ok(())
}

fn pack_cmd(a: &Args) -> Result<()> {
    let data = read_json(a.file()?)?;
    let signer = load_signer(a.get("key").unwrap_or("keys/publisher.private.jwk"))?;
    let passphrase = if a.flag("encrypt") {
        let p = std::env::var("BSR_PASSPHRASE").map_err(|_| "--encrypt needs BSR_PASSPHRASE set".to_string())?;
        if p.chars().count() < 8 { return Err("passphrase must be at least 8 characters".into()); }
        Some(p)
    } else { None };
    let bytes = pack(&data["meta"], &data["content"], &signer, &PackOptions { passphrase: passphrase.as_deref(), iterations: None })
        .map_err(|e| e.to_string())?;
    let out = a.need("out")?;
    fs::write(out, &bytes).map_err(|e| format!("{out}: {e}"))?;
    println!("{out}: {} KiB, signed by {}{}", bytes.len() / 1024, key_fingerprint(&signer.public_key_b64()),
        if passphrase.is_some() { ", encrypted" } else { "" });

    if a.flag("library") {
        let out_path = Path::new(out);
        let index_path = out_path.with_file_name("index.json");
        let mut index = read_json(index_path.to_str().unwrap()).unwrap_or_else(|_| json!({"packages": []}));
        let file = out_path.file_name().unwrap().to_string_lossy().to_string();
        let m = &data["meta"];
        let entry = json!({"file": file, "id": m["id"], "name": m["name"], "abbr": m["abbr"], "lang": m["lang"], "encrypted": passphrase.is_some()});
        let list = index["packages"].as_array_mut().ok_or("index.json: no packages list")?;
        list.retain(|p| p["file"] != file.as_str());
        list.push(entry);
        fs::write(&index_path, format!("{:#}\n", index)).map_err(|e| e.to_string())?;
        println!("listed in {}", index_path.display());
    }
    Ok(())
}

/// A Kokoro voice table: the voices the English presets use (or, with `--section mandarin`, the
/// Mandarin presets).
fn kvx_cmd(a: &Args) -> Result<()> {
    let manifest = read_json(a.file()?)?;
    let npz = fs::read(a.need("voices")?).map_err(|e| format!("{}: {e}", a.need("voices").unwrap()))?;
    let section = a.get("section").unwrap_or("english");
    let presets = manifest[section]["presets"].as_array().ok_or_else(|| format!("no {section} presets in the voice list"))?;
    let mut names: Vec<String> = Vec::new();
    for p in presets {
        let recipe = p["recipe"].as_str().ok_or("a preset has no recipe")?;
        for (name, _) in bsr_kokoro::parse_recipe(recipe).map_err(|e| e.to_string())? {
            if !names.contains(&name) { names.push(name); }
        }
    }
    let keep: Vec<&str> = names.iter().map(String::as_str).collect();
    let voices = bsr_kokoro::voices_from_npz(&npz, &keep).map_err(|e| e.to_string())?;
    let table = bsr_kokoro::Voices::to_bytes(&voices).map_err(|e| e.to_string())?;
    let out = a.need("out")?;
    fs::write(out, &table).map_err(|e| format!("{out}: {e}"))?;
    println!("{out}: {} voices for {} presets", names.len(), presets.len());
    Ok(())
}

fn verify(a: &Args) -> Result<()> {
    let file = a.file()?;
    let bytes = fs::read(file).map_err(|e| format!("{file}: {e}"))?;
    let keys = trusted_from_js(a.get("trusted").unwrap_or("app/js/trusted-keys.js")).unwrap_or_default();
    let pass = if is_encrypted(&bytes).map_err(|e| e.to_string())? {
        Some(std::env::var("BSR_PASSPHRASE").map_err(|_| "encrypted: set BSR_PASSPHRASE".to_string())?)
    } else { None };
    let u = unpack(&bytes, pass.as_deref(), &keys).map_err(|e| format!("{}: {e}", e.code()))?;
    let books = u.content["books"].as_array().map_or(0, Vec::len);
    match &u.verification {
        Verification::Trusted { publisher, fingerprint } => println!("OK  {} — signed by {publisher} ({fingerprint}), {books} books", u.meta["name"].as_str().unwrap_or("?")),
        Verification::Untrusted { fingerprint } => println!("OK  {} — valid signature from UNKNOWN key {fingerprint}, {books} books", u.meta["name"].as_str().unwrap_or("?")),
    }
    Ok(())
}

/// Sign a download list: SHA256SUMS → SHA256SUMS.sig (raw Ed25519, see bsr_core::sums).
fn sign_sums(a: &Args) -> Result<()> {
    let file = a.file()?;
    let text = fs::read(file).map_err(|e| format!("{file}: {e}"))?;
    if !bsr_core::sums::is_checksum_list(&text) {
        return Err(format!("{file}: not a SHA256SUMS listing"));
    }
    let signer = load_signer(a.need("key")?)?;
    let sig = bsr_core::sums::sign_checksum_list(&signer, &text).map_err(|e| e.to_string())?;
    let out = format!("{file}.sig");
    if Path::new(&out).exists() && !a.flag("force") {
        return Err(format!("{out} already exists (use --force to replace it)"));
    }
    fs::write(&out, sig).map_err(|e| format!("{out}: {e}"))?;
    println!("{out}: signed {} files with {}", text.split(|&b| b == b'\n').filter(|l| !l.is_empty()).count(), key_fingerprint(&signer.public_key_b64()));
    Ok(())
}

fn verify_sums(a: &Args) -> Result<()> {
    let file = a.file()?;
    let sig_path = a.get("sig").map(str::to_string).unwrap_or_else(|| format!("{file}.sig"));
    let text = fs::read(file).map_err(|e| format!("{file}: {e}"))?;
    let sig = fs::read(&sig_path).map_err(|e| format!("{sig_path}: {e}"))?;
    let keys = trusted_from_js(a.get("trusted").unwrap_or("app/js/trusted-keys.js"))?;
    match keys.iter().find(|k| bsr_core::sums::verify_checksum_list(&text, &sig, &k.public_key)) {
        Some(k) => { println!("OK  {file} — signed by {} ({})", k.name, key_fingerprint(&k.public_key)); Ok(()) }
        None => Err(format!("{file}: BAD or unknown signature ({sig_path})")),
    }
}

/// `bsr voicepack female-arabic-1 --out voice-ar-female-arabic-1.bsv`: the voice's files, found in
/// the app's voice bundle or models/piper (or each --dir), checked against voices.json.
fn voicepack_cmd(a: &Args, dirs: &[String]) -> Result<()> {
    let id = a.file()?;
    let manifest = read_json(a.get("voices").unwrap_or("voices/voices.json"))?;
    let pins = bsr_core::voicepack::pins(&manifest);
    let (title, lang, names) = if id == "english" {
        let e = &manifest["english"];
        ("English voices".to_string(), "en".to_string(), vec![e["model"].as_str().unwrap_or_default().to_string(), e["voices"].as_str().unwrap_or_default().to_string()])
    } else if id == "mandarin" {
        let z = &manifest["mandarin"];
        let names = ["model", "voices", "g2p"].map(|k| z[k].as_str().unwrap_or_default().to_string()).to_vec();
        ("Mandarin voices".to_string(), "zh".to_string(), names)
    } else {
        let v = manifest["piper"].as_array().into_iter().flatten().find(|v| v["id"] == id)
            .ok_or_else(|| format!("no voice {id} in voices.json"))?;
        let lang = v["lang"].as_str().unwrap_or_default().to_string();
        (format!("{} voice ({id})", lang_name(&lang)), lang, vec![v["model"].as_str().unwrap_or_default().to_string(), v["config"].as_str().unwrap_or_default().to_string()])
    };
    let mut files = Vec::new();
    for n in &names {
        let path = dirs.iter().map(|d| Path::new(d).join(n)).find(|p| p.is_file())
            .ok_or_else(|| format!("{n} not found in {}", dirs.join(", ")))?;
        files.push((n.as_str(), fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?));
    }
    let refs: Vec<(&str, &[u8])> = files.iter().map(|(n, d)| (*n, d.as_slice())).collect();
    let out = a.need("out")?;
    let mut buf = Vec::new();
    bsr_core::voicepack::write(&mut buf, &title, &lang, &refs, &pins).map_err(|e| e.to_string())?;
    fs::write(out, &buf).map_err(|e| format!("{out}: {e}"))?;
    println!("{out}: {title}, {} files, {:.1} MB", refs.len(), buf.len() as f64 / 1e6);
    Ok(())
}

fn lang_name(code: &str) -> &str {
    match code {
        "en" => "English", "he" => "Hebrew", "grc" => "Greek", "ar" => "Arabic", "fa" => "Persian",
        "fr" => "French", "ko" => "Korean", "es" => "Spanish", "pt" => "Portuguese", "de" => "German",
        "ru" => "Russian", "uk" => "Ukrainian", "pl" => "Polish", "cs" => "Czech", "sk" => "Slovak",
        "sr" => "Serbian", "it" => "Italian", "nl" => "Dutch", "hu" => "Hungarian", "da" => "Danish",
        "tr" => "Turkish", "zh" => "Chinese", "vi" => "Vietnamese", "hi" => "Hindi", "ur" => "Urdu", "bn" => "Bengali",
        "ta" => "Tamil", "te" => "Telugu", "mr" => "Marathi", "gu" => "Gujarati", "kn" => "Kannada",
        "ne" => "Nepali", "sw" => "Swahili", other => other,
    }
}

fn main() -> ExitCode {
    let mut raw = std::env::args().skip(1);
    let cmd = raw.next().unwrap_or_default();
    let result = match cmd.as_str() {
        "keygen" => Args::parse(raw, &["force"]).and_then(|a| keygen(&a)),
        "import-vpl" => Args::parse(raw, &["verbatim", "brace-notes"]).and_then(|a| import(&a)),
        "import-usfm" => Args::parse(raw, &[]).and_then(|a| import_usfm(&a)),
        "add-footnotes" => Args::parse(raw, &[]).and_then(|a| add_footnotes(&a)),
        "pack" => Args::parse(raw, &["encrypt", "library"]).and_then(|a| pack_cmd(&a)),
        "verify" => Args::parse(raw, &[]).and_then(|a| verify(&a)),
        "sign-sums" => Args::parse(raw, &["force"]).and_then(|a| sign_sums(&a)),
        "verify-sums" => Args::parse(raw, &[]).and_then(|a| verify_sums(&a)),
        "kvx" => Args::parse(raw, &[]).and_then(|a| kvx_cmd(&a)),
        "voicepack" => {
            // --dir may be given more than once; the default looks where the build keeps voices.
            let raw: Vec<String> = raw.collect();
            let mut dirs = Vec::new();
            let mut rest = Vec::new();
            let mut it = raw.into_iter();
            while let Some(x) = it.next() {
                if x == "--dir" { dirs.extend(it.next()); } else { rest.push(x); }
            }
            if dirs.is_empty() {
                dirs = vec!["rust/crates/bsr-app/voices-bundle/voices".into(), "models/piper".into(), "models/kokoro".into()];
            }
            Args::parse(rest.into_iter(), &[]).and_then(|a| voicepack_cmd(&a, &dirs))
        }
        "resign" => Args::parse(raw, &[]).and_then(|a| resign(&a)),
        "key" => { let sub = raw.next().unwrap_or_default(); Args::parse(raw, &["force"]).and_then(|a| key_cmd(&sub, &a)) }
        "trust" => { let sub = raw.next().unwrap_or_default(); Args::parse(raw, &[]).and_then(|a| trust_cmd(&sub, &a)) }
        _ => Err("usage: bsr <key|trust|import-vpl|import-usfm|add-footnotes|pack|voicepack|kvx|resign|verify|sign-sums|verify-sums> ... (see docs/SIGNING.md and the source header)".into()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => { eprintln!("bsr: {e}"); ExitCode::FAILURE }
    }
}
