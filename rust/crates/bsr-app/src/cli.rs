//! The command line: reading the Bible in a terminal, for Braille displays, screen readers and
//! SSH sessions.
//!
//! ```text
//! bible-speed-reader read John 3:16-18 [--tr kjv] [--notes]
//! bible-speed-reader search "living water" [--tr bsb] [--ot|--nt|--book John] [--limit 50]
//! bible-speed-reader rsvp John 3 [--wpm 300]          one word at a time
//! bible-speed-reader listen John 3 [--voice ID]         read aloud, each verse printed as it is spoken
//! bible-speed-reader speak "any text" [--lang he]       say any text (or what comes in on stdin)
//! bible-speed-reader list | voices | verify FILE.bsr | shell | --help | --version
//! ```
//!
//! Output is made for Braille: plain text, one verse per line, no colours, symbols or emoji, and
//! words ("verified") instead of signs. It reads the same verified Bibles as the app and never
//! connects to anything. Nothing is written to disk; `shell` keeps what you read out of the
//! shell's history file.

use std::collections::HashMap;
use std::io::{self, BufRead, IsTerminal, Read, Write};
use std::path::PathBuf;
use std::sync::Arc;

use bsr_core::{trusted_keys_from_js, unpack, TrustedKey, Verification};
use serde_json::Value;
use unicode_normalization::char::is_combining_mark;
use unicode_normalization::UnicodeNormalization;

const COMMANDS: &[&str] = &["read", "search", "rsvp", "listen", "speak", "voices", "list", "verify", "shell", "help", "--help", "-h", "version", "--version", "-V"];

/// Where this copy of the app keeps its files: for the voices (listen, speak, voices).
pub struct Env {
    /// The app's resources folder (the built-in voices are in its voices/).
    pub resources: Option<PathBuf>,
    /// The app's id, which names its data folders (voices the reader added).
    pub identifier: String,
}

/// Runs a command if the arguments ask for one. `None`: no command, so open the window as usual.
pub fn main(args: &[String], get: &dyn Fn(&str) -> Option<Vec<u8>>, env: &Env) -> Option<i32> {
    let first = args.first()?;
    if first.starts_with("-psn_") {
        return None; // older macOS passes a process serial number when opened from Finder
    }
    if !COMMANDS.contains(&first.as_str()) {
        eprintln!("Unknown command: {first}. For the list of commands: bible-speed-reader --help");
        return Some(2);
    }
    let lib = match Library::load(get) {
        Ok(l) => l,
        Err(e) => { eprintln!("{e}"); return Some(1); }
    };
    let mut out = io::stdout().lock();
    let code = match run(&lib, env, args, &mut out) {
        Ok(()) => 0,
        Err(Fail::Usage(m)) => { eprintln!("{m}"); 2 }
        Err(Fail::Other(m)) => { eprintln!("{m}"); 1 }
    };
    out.flush().ok();
    Some(code)
}

enum Fail {
    Usage(String),
    Other(String),
}
type Res<T> = Result<T, Fail>;
fn usage<T>(m: impl Into<String>) -> Res<T> { Err(Fail::Usage(m.into())) }
fn other<T>(m: impl Into<String>) -> Res<T> { Err(Fail::Other(m.into())) }

const HELP: &str = "Bible Speed Reader, command line. Plain text, one verse per line, for Braille displays,
screen readers and terminals. Works offline and never connects to anything.

Commands:
  read REFERENCE          Print verses. Examples: John 3:16, John 3:16-18, John 3, Psalm 23,
                          Gen 1:1-2:3, Jude 5
  rsvp REFERENCE          Speed reading: show the passage one word at a time, in place.
  listen REFERENCE        Read the passage aloud with the app's built-in voices, printing each
                          verse as it is spoken. Ctrl+C stops.
  speak TEXT              Say any text aloud (or the text sent to it, e.g. from a file).
  voices                  The built-in voices for each language, with their ids.
  search WORDS            Find verses with these words, in this order. Ignores capitals,
                          Greek accents and Hebrew vowel points.
  list                    The translations in this app, and whether each one is verified.
  verify FILE             Check a Bible file (.bsr) before you open it.
  shell                   Read and search interactively (see Privacy below).
  --version               The app's version.

Options:
  --tr ID                 The translation, for example kjv, bsb, wlc, sblgnt (default: kjv).
  --notes                 With read: also print the translation's footnotes.
  --ot, --nt, --book NAME With search: only the Old Testament, New Testament, or one book.
  --limit N               With search: show at most N verses (default 50).
  --wpm N                 With rsvp: words per minute (default 300).
  --voice ID              With listen and speak: the voice (see voices; default: the language's).
  --rate X                With listen and speak: speed, 0.5 to 2 (default 1).
  --lang CODE             With speak: the language of the text, e.g. en, he, grc (default en).

Privacy: your terminal may save the commands you type, references included, in a history
file (for bash, ~/.bash_history). Use the shell command to read and search without that, or
start a command with a space (bash leaves those out when HISTCONTROL includes ignorespace).";

// ---------- the library: bundled, verified Bibles ----------

struct Entry {
    file: String,
    id: String,
    abbr: String,
    name: String,
    lang: String,
}

struct BookNames {
    /// (normalized key, book id), in canonical order.
    keys: Vec<(String, String)>,
    english: HashMap<String, String>,
    single_chapter: Vec<String>,
}

struct Library<'a> {
    get: &'a dyn Fn(&str) -> Option<Vec<u8>>,
    trusted: Vec<TrustedKey>,
    entries: Vec<Entry>,
    names: BookNames,
}

impl<'a> Library<'a> {
    fn load(get: &'a dyn Fn(&str) -> Option<Vec<u8>>) -> Result<Self, String> {
        let text = |p: &str| get(p).map(|b| String::from_utf8_lossy(&b).into_owned());
        let trusted = text("js/trusted-keys.js").map(|t| trusted_keys_from_js(&t)).unwrap_or_default();
        let index: Value = text("library/index.json")
            .and_then(|t| serde_json::from_str(&t).ok())
            .ok_or("The app's Bible library is missing.")?;
        let entries = index["packages"].as_array().into_iter().flatten().filter_map(|p| {
            let s = |k: &str| p[k].as_str().unwrap_or("").to_string();
            (!s("file").is_empty()).then(|| Entry { file: s("file"), id: s("id"), abbr: s("abbr"), name: s("name"), lang: s("lang") })
        }).collect();
        let names = book_names(&text("js/books.js").ok_or("The app's book list is missing.")?);
        Ok(Library { get, trusted, entries, names })
    }

    fn entry(&self, tr: Option<&str>) -> Res<&Entry> {
        let want = tr.unwrap_or("kjv").to_lowercase();
        self.entries.iter().find(|e| e.id.to_lowercase() == want || e.abbr.to_lowercase() == want)
            .map_or_else(|| usage(format!("No translation called {want}. See: bible-speed-reader list")), Ok)
    }

    fn bytes(&self, e: &Entry) -> Res<Vec<u8>> {
        (self.get)(&format!("library/{}", e.file)).ok_or_else(|| Fail::Other(format!("{} is not installed.", e.abbr)))
    }

    fn open(&self, e: &Entry) -> Res<Bible> {
        Bible::from_bytes(&self.bytes(e)?, &self.trusted, &self.names)
    }
}

/// Book names and aliases from the app's own list (app/js/books.js), so both stay the same.
fn book_names(js: &str) -> BookNames {
    let mut keys = Vec::new();
    let mut english = HashMap::new();
    let mut single_chapter = Vec::new();
    for line in js.lines() {
        let t = line.trim();
        if t.starts_with("['") {
            let parts: Vec<&str> = t.split('\'').collect(); // [ id , name , aliases ]
            if parts.len() >= 6 {
                let (id, name, aliases) = (parts[1], parts[3], parts[5]);
                english.insert(id.to_string(), name.to_string());
                for k in [name, id].into_iter().chain(aliases.split(' ')) {
                    let k = norm_book(k);
                    if !k.is_empty() { keys.push((k, id.to_string())); }
                }
            }
        } else if t.starts_with("export const SINGLE_CHAPTER") {
            single_chapter = t.split('\'').skip(1).step_by(2).map(str::to_string).collect();
        }
    }
    BookNames { keys, english, single_chapter }
}

/// "1st John", "I John", "1 John." and "1john" all become "1john".
fn norm_book(s: &str) -> String {
    let mut t: String = s.nfkc().collect::<String>().to_lowercase().trim().to_string();
    for (prefixes, n, needs_space) in [(&["iii", "third", "3rd"][..], "3", false), (&["ii", "second", "2nd"][..], "2", false), (&["i", "first", "1st"][..], "1", true)] {
        if let Some(p) = prefixes.iter().find(|p| {
            t.strip_prefix(**p).is_some_and(|rest| if needs_space { rest.starts_with(char::is_whitespace) } else { rest.starts_with(char::is_whitespace) || rest.chars().next().is_some_and(char::is_alphabetic) })
        }) {
            t = format!("{n}{}", &t[p.len()..]);
            break;
        }
    }
    t.chars().filter(|c| !c.is_whitespace() && *c != '.').collect()
}

// ---------- one translation ----------

struct Book {
    id: String,
    name: String,
    chapters: Vec<Vec<String>>,
    notes: HashMap<(usize, usize), Vec<String>>,
    /// One chapter only (Jude, Philemon…): references are just verse numbers, "Jude 5".
    single: bool,
}

struct Bible {
    abbr: String,
    lang: String,
    attribution: Option<String>,
    books: Vec<Book>,
}

impl Bible {
    fn from_bytes(bytes: &[u8], trusted: &[TrustedKey], names: &BookNames) -> Res<Bible> {
        let u = unpack(bytes, None, trusted).map_err(|e| Fail::Other(format!("This Bible could not be opened: {e}")))?;
        let s = |k: &str| u.meta[k].as_str().map(str::to_string);
        let books = u.content["books"].as_array().into_iter().flatten().map(|b| {
            let id = b["id"].as_str().unwrap_or("").to_string();
            let chapters: Vec<Vec<String>> = b["chapters"].as_array().into_iter().flatten()
                .map(|c| c.as_array().into_iter().flatten().map(|v| v.as_str().unwrap_or("").to_string()).collect())
                .collect();
            let mut notes: HashMap<(usize, usize), Vec<String>> = HashMap::new();
            for n in b["footnotes"].as_array().into_iter().flatten() {
                if let (Some(c), Some(v), Some(t)) = (n[0].as_u64(), n[1].as_u64(), n[2].as_str()) {
                    if c >= 1 && v >= 1 { notes.entry((c as usize - 1, v as usize - 1)).or_default().push(t.to_string()); }
                }
            }
            let name = b["name"].as_str().map(str::to_string)
                .unwrap_or_else(|| names.english.get(&id).cloned().unwrap_or_else(|| id.clone()));
            let single = names.single_chapter.contains(&id) && chapters.len() == 1;
            Book { id, name, chapters, notes, single }
        }).collect();
        Ok(Bible { abbr: s("abbr").or_else(|| s("name")).unwrap_or_default(), lang: s("lang").unwrap_or_else(|| "en".into()), attribution: s("attribution"), books })
    }

    fn book(&self, id: &str) -> Option<usize> { self.books.iter().position(|b| b.id == id) }
}

// ---------- references ----------

/// A passage: book index, then first and last (chapter, verse), 0-based and inclusive.
#[derive(Debug, PartialEq)]
struct Passage {
    book: usize,
    from: (usize, usize),
    to: (usize, usize),
}

fn resolve_book(names: &BookNames, bible: &Bible, s: &str) -> Option<String> {
    let k = norm_book(s);
    if k.is_empty() { return None; }
    let own: Vec<(String, String)> = bible.books.iter().map(|b| (norm_book(&b.name), b.id.clone())).collect();
    let all = || names.keys.iter().chain(own.iter());
    if let Some((_, id)) = all().find(|(n, _)| *n == k) { return Some(id.clone()); }
    let mut hits: Vec<&String> = all().filter(|(n, _)| n.starts_with(&k)).map(|(_, id)| id).collect();
    hits.dedup();
    hits.sort(); hits.dedup();
    (hits.len() == 1).then(|| hits[0].clone())
}

fn parse_passage(names: &BookNames, bible: &Bible, input: &str) -> Res<Passage> {
    let input = input.trim();
    // The book is everything before the first number that follows a letter: "1 John 3:16" → "1 John".
    let mut split = input.len();
    let mut seen_letter = false;
    for (i, c) in input.char_indices() {
        if c.is_alphabetic() { seen_letter = true; }
        if c.is_ascii_digit() && seen_letter { split = i; break; }
    }
    let (book_part, nums) = input.split_at(split);
    let id = resolve_book(names, bible, book_part)
        .ok_or_else(|| Fail::Usage(format!("Unknown book: {}. Try a name like John, 1 Cor or Psalm.", book_part.trim())))?;
    let b = bible.book(&id).ok_or_else(|| Fail::Other(format!("{} is not in the {}.", names.english.get(&id).unwrap_or(&id), bible.abbr)))?;
    let chapters = &bible.books[b].chapters;
    let last_of = |c: usize| (c, chapters[c].len().saturating_sub(1));
    let nums: String = nums.chars().filter(|c| !c.is_whitespace()).map(|c| if matches!(c, '–' | '—') { '-' } else if matches!(c, '.' | ',') { ':' } else { c }).collect();
    if nums.is_empty() {
        return Ok(Passage { book: b, from: (0, 0), to: last_of(chapters.len() - 1) });
    }
    let bad = || Fail::Usage(format!("Can't read the reference: {input}. Examples: John 3:16, John 3:16-18, John 3"));
    let num = |s: &str| s.parse::<usize>().ok().filter(|n| *n >= 1).ok_or_else(bad);
    let (a, z) = match nums.split_once('-') { Some((a, z)) => (a, Some(z)), None => (nums.as_str(), None) };
    let single = names.single_chapter.contains(&id);
    let point = |s: &str| -> Res<(usize, Option<usize>)> {
        match s.split_once(':') {
            Some((c, v)) => Ok((num(c)? - 1, Some(num(v)? - 1))),
            None if single => Ok((0, Some(num(s)? - 1))), // "Jude 5" is verse 5
            None => Ok((num(s)? - 1, None)),
        }
    };
    let (c1, v1) = point(a)?;
    let from = (c1, v1.unwrap_or(0));
    let to = match (z, v1) {
        (None, Some(v)) => (c1, v),
        (None, None) => last_of(c1.min(chapters.len() - 1)),
        (Some(z), Some(_)) if z.contains(':') => { let (c2, v2) = point(z)?; (c2, v2.unwrap_or(0)) }
        (Some(z), Some(_)) => (c1, num(z)? - 1),          // John 3:16-18
        (Some(z), None) => last_of(num(z)? - 1),          // John 3-4
    };
    let check = |(c, v): (usize, usize)| c < chapters.len() && v < chapters[c].len();
    if !check(from) {
        return other(format!("{} has no {}.", bible.books[b].name, if v1.is_some() { format!("{}:{}", from.0 + 1, from.1 + 1) } else { format!("chapter {}", from.0 + 1) }));
    }
    let to = if to.0 >= chapters.len() { last_of(chapters.len() - 1) } else { (to.0, to.1.min(chapters[to.0].len() - 1)) };
    if to < from { return Err(bad()); }
    Ok(Passage { book: b, from, to })
}

fn label(bible: &Bible, p: &Passage) -> String {
    let name = &bible.books[p.book].name;
    let last = |c: usize| bible.books[p.book].chapters[c].len() - 1;
    let whole = |c1: usize, c2: usize| p.from == (c1, 0) && p.to == (c2, last(c2));
    if whole(0, bible.books[p.book].chapters.len() - 1) && bible.books[p.book].chapters.len() > 1 { return name.clone(); }
    if p.from.0 == p.to.0 && whole(p.from.0, p.from.0) { return format!("{name} {}", p.from.0 + 1); }
    if whole(p.from.0, p.to.0) { return format!("{name} {}-{}", p.from.0 + 1, p.to.0 + 1); }
    let (a, z) = (p.from, p.to);
    if bible.books[p.book].single {
        return if a == z { format!("{name} {}", a.1 + 1) } else { format!("{name} {}-{}", a.1 + 1, z.1 + 1) };
    }
    if a == z { format!("{name} {}:{}", a.0 + 1, a.1 + 1) }
    else if a.0 == z.0 { format!("{name} {}:{}-{}", a.0 + 1, a.1 + 1, z.1 + 1) }
    else { format!("{name} {}:{}-{}:{}", a.0 + 1, a.1 + 1, z.0 + 1, z.1 + 1) }
}

// ---------- commands ----------

struct Opts {
    tr: Option<String>,
    notes: bool,
    scope: Option<String>,
    limit: usize,
    wpm: u32,
    voice: Option<String>,
    rate: f64,
    lang: Option<String>,
    words: Vec<String>,
}

fn parse_opts(args: &[String]) -> Res<Opts> {
    let mut o = Opts { tr: None, notes: false, scope: None, limit: 50, wpm: 300, voice: None, rate: 1.0, lang: None, words: vec![] };
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut value = |name: &str| it.next().cloned().map_or_else(|| usage(format!("{name} needs a value.")), Ok);
        match a.as_str() {
            "--tr" | "-t" => o.tr = Some(value("--tr")?),
            "--notes" => o.notes = true,
            "--ot" => o.scope = Some("ot".into()),
            "--nt" => o.scope = Some("nt".into()),
            "--book" => o.scope = Some(format!("book:{}", value("--book")?)),
            "--limit" => o.limit = value("--limit")?.parse().ok().filter(|n| *n > 0).map_or_else(|| usage("--limit needs a number."), Ok)?,
            "--wpm" => o.wpm = value("--wpm")?.parse().ok().filter(|n| (50..=1500).contains(n)).map_or_else(|| usage("--wpm needs a number from 50 to 1500."), Ok)?,
            "--voice" => o.voice = Some(value("--voice")?),
            "--rate" => o.rate = value("--rate")?.parse().ok().filter(|r: &f64| (0.5..=2.0).contains(r)).map_or_else(|| usage("--rate needs a number from 0.5 to 2."), Ok)?,
            "--lang" => o.lang = Some(value("--lang")?),
            s if s.starts_with("--") => return usage(format!("Unknown option: {s}. See: bible-speed-reader --help")),
            s => o.words.push(s.to_string()),
        }
    }
    Ok(o)
}

fn run(lib: &Library, env: &Env, args: &[String], out: &mut dyn Write) -> Res<()> {
    let (cmd, rest) = (args[0].as_str(), &args[1..]);
    match cmd {
        "help" | "--help" | "-h" => w(out, HELP),
        "version" | "--version" | "-V" => w(out, &format!("Bible Speed Reader {}", env!("CARGO_PKG_VERSION"))),
        "list" => list(lib, out),
        "verify" => verify(lib, rest, out),
        "read" => { let o = parse_opts(rest)?; let bible = lib.open(lib.entry(o.tr.as_deref())?)?; read(lib, &bible, &o.words.join(" "), o.notes, out) }
        "search" => { let o = parse_opts(rest)?; let bible = lib.open(lib.entry(o.tr.as_deref())?)?; search(lib, &bible, &o.words.join(" "), o.scope.as_deref(), o.limit, out) }
        "shell" => shell(lib, rest, out),
        "rsvp" => { let o = parse_opts(rest)?; let bible = lib.open(lib.entry(o.tr.as_deref())?)?; rsvp(lib, &bible, &o, out) }
        "listen" => { let o = parse_opts(rest)?; let bible = lib.open(lib.entry(o.tr.as_deref())?)?; listen(lib, env, &bible, &o, out) }
        "speak" => speak(env, &parse_opts(rest)?, out),
        "voices" => voice_list(env, out),
        _ => usage("Unknown command."),
    }
}

fn w(out: &mut dyn Write, s: &str) -> Res<()> {
    match writeln!(out, "{s}") {
        // The reader stopped reading (e.g. `| head`): just stop.
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => std::process::exit(0),
        r => r.map_err(|e| Fail::Other(e.to_string())),
    }
}

fn verified_words(v: &Verification) -> String {
    match v {
        Verification::Trusted { publisher, fingerprint } => format!("verified, signed by {publisher} (fingerprint {fingerprint})"),
        Verification::Untrusted { fingerprint } => format!("NOT verified: signed by an unknown publisher (fingerprint {fingerprint})"),
    }
}

fn list(lib: &Library, out: &mut dyn Write) -> Res<()> {
    w(out, "Translations in this app:")?;
    for e in &lib.entries {
        // Only the signature matters here, not the text.
        let status = match lib.bytes(e).and_then(|b| unpack(&b, None, &lib.trusted).map_err(|x| Fail::Other(x.to_string()))) {
            Ok(u) => verified_words(&u.verification),
            Err(Fail::Other(m) | Fail::Usage(m)) => m,
        };
        let lang = crate::speech::TEXT_LANGS.iter().find(|(id, _)| *id == e.lang).map_or(e.lang.as_str(), |(_, name)| name);
        w(out, &format!("{} ({}): {}, {}. {}", e.abbr, e.id, e.name, lang, status))?;
    }
    w(out, "Use one with --tr, for example: bible-speed-reader read John 1 --tr bsb")
}

fn verify(lib: &Library, rest: &[String], out: &mut dyn Write) -> Res<()> {
    let [path] = rest else { return usage("Usage: bible-speed-reader verify FILE.bsr") };
    let bytes = std::fs::read(path).map_err(|e| Fail::Other(format!("Can't read {path}: {e}")))?;
    if bsr_core::package::is_encrypted(&bytes).unwrap_or(false) {
        return other("This Bible file is locked with a passphrase. Open it in the app to check it.");
    }
    match unpack(&bytes, None, &lib.trusted) {
        Ok(u) => {
            let name = u.meta["name"].as_str().unwrap_or("Unnamed");
            w(out, &format!("{name}: the file is intact and {}.", verified_words(&u.verification)))?;
            if let Verification::Untrusted { .. } = u.verification { return other("Only use it if you trust where it came from."); }
            Ok(())
        }
        Err(e) => other(format!("Do not use this file: {e}")),
    }
}

fn read(lib: &Library, bible: &Bible, reference: &str, notes: bool, out: &mut dyn Write) -> Res<()> {
    if reference.trim().is_empty() { return usage("Which passage? For example: bible-speed-reader read John 3:16"); }
    let p = parse_passage(&lib.names, bible, reference)?;
    print_passage(bible, &p, notes, out)
}

fn print_passage(bible: &Bible, p: &Passage, notes: bool, out: &mut dyn Write) -> Res<()> {
    let book = &bible.books[p.book];
    w(out, &format!("{} ({})", label(bible, p), bible.abbr))?;
    for c in p.from.0..=p.to.0 {
        if c > p.from.0 { w(out, "")?; w(out, &format!("{} {}", book.name, c + 1))?; }
        let first = if c == p.from.0 { p.from.1 } else { 0 };
        let last = if c == p.to.0 { p.to.1 } else { book.chapters[c].len() - 1 };
        for v in first..=last {
            w(out, &format!("{} {}", v + 1, book.chapters[c][v]))?;
            if notes {
                for n in book.notes.get(&(c, v)).into_iter().flatten() { w(out, &format!("  Note: {n}"))?; }
            }
        }
    }
    credit(bible, out)
}

/// Licensed texts (SBLGNT, CC BY) must be credited wherever they are shown.
fn credit(bible: &Bible, out: &mut dyn Write) -> Res<()> {
    if let Some(a) = &bible.attribution { w(out, "")?; w(out, a)?; }
    Ok(())
}

/// Case-, accent- and pointing-insensitive, like the app's search.
fn fold(s: &str) -> String {
    let t: String = s.nfd().filter(|c| !is_combining_mark(*c)).collect::<String>().to_lowercase().replace('ς', "σ");
    let t: String = t.chars().filter(|c| c.is_alphanumeric() || c.is_whitespace()).collect();
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Where the New Testament starts in the canonical order.
fn nt_start() -> usize {
    bsr_core::books::BOOK_IDS.iter().position(|b| *b == "MAT").unwrap_or(39)
}

fn search(lib: &Library, bible: &Bible, query: &str, scope: Option<&str>, limit: usize, out: &mut dyn Write) -> Res<()> {
    let q = fold(query);
    if q.is_empty() { return usage("Search for what? For example: bible-speed-reader search \"living water\""); }
    let canon = |id: &str| bsr_core::books::BOOK_IDS.iter().position(|b| *b == id).unwrap_or(usize::MAX);
    let only = match scope {
        Some(s) if s.starts_with("book:") => Some(resolve_book(&lib.names, bible, &s[5..]).ok_or_else(|| Fail::Usage(format!("Unknown book: {}", &s[5..])))?),
        _ => None,
    };
    let mut hits = Vec::new();
    let mut total = 0;
    for book in &bible.books {
        let n = canon(&book.id);
        let keep = match scope {
            Some("ot") => n < nt_start(),
            Some("nt") => (nt_start()..bsr_core::books::BOOK_IDS.len()).contains(&n),
            _ => only.as_ref().is_none_or(|id| *id == book.id),
        };
        if !keep { continue; }
        for (c, ch) in book.chapters.iter().enumerate() {
            for (v, text) in ch.iter().enumerate() {
                if fold(text).contains(&q) {
                    total += 1;
                    if hits.len() < limit {
                        let at = if book.single { format!("{}", v + 1) } else { format!("{}:{}", c + 1, v + 1) };
                        hits.push(format!("{} {at} {}", book.name, text));
                    }
                }
            }
        }
    }
    if total == 0 { return w(out, &format!("No verses found for \"{query}\" in the {}.", bible.abbr)); }
    w(out, &format!("{total} {} found for \"{query}\" in the {}{}.", if total == 1 { "verse" } else { "verses" }, bible.abbr,
        if total > hits.len() { format!(", showing the first {}", hits.len()) } else { String::new() }))?;
    for h in &hits { w(out, h)?; }
    if total > hits.len() { w(out, &format!("To see more, add --limit {total}."))?; }
    credit(bible, out)
}

// ---------- interactive ----------

const SHELL_HELP: &str = "Type a reference to read it, for example: John 3:16, John 3, Psalm 23.
  next, n         the next chapter        previous, p     the previous chapter
  search WORDS    find verses             tr ID           change translation (list shows them)
  notes on/off    footnotes with verses   list            the translations
  help            this help               quit, q         leave
Nothing you type here is saved.";

// ---------- rsvp, listen, speak ----------

/// Each verse of a passage, in order: (chapter, verse), 0-based.
fn verses_of(bible: &Bible, p: &Passage) -> Vec<(usize, usize)> {
    let book = &bible.books[p.book];
    (p.from.0..=p.to.0).flat_map(|c| {
        let first = if c == p.from.0 { p.from.1 } else { 0 };
        let last = if c == p.to.0 { p.to.1 } else { book.chapters[c].len() - 1 };
        (first..=last).map(move |v| (c, v))
    }).collect()
}

/// How long a word stays, like the app: longer after a comma, longer still at the end of a sentence.
fn word_time(word: &str, wpm: u32) -> std::time::Duration {
    let base = 60.0 / wpm as f64;
    let f = match word.trim_end_matches(['"', '\'', ')', '”', '’', '»', ']']).chars().last() {
        Some('.' | '!' | '?' | ';' | '।' | '。' | '؟' | '·') => 2.5,
        Some(',' | ':' | '،' | '、' | '，') => 1.6,
        _ => 1.0,
    };
    std::time::Duration::from_secs_f64(base * f * (1.0 + (word.chars().count().saturating_sub(8) as f64) * 0.05))
}

fn rsvp(lib: &Library, bible: &Bible, o: &Opts, out: &mut dyn Write) -> Res<()> {
    let reference = o.words.join(" ");
    if reference.trim().is_empty() { return usage("Which passage? For example: bible-speed-reader rsvp John 3 --wpm 300"); }
    let p = parse_passage(&lib.names, bible, &reference)?;
    let book = &bible.books[p.book];
    w(out, &format!("{} ({}), {} words per minute. Ctrl+C stops.", label(bible, &p), bible.abbr, o.wpm))?;
    // In a terminal each word replaces the last on one line; otherwise (a file, a pipe), one per line.
    let in_place = io::stdout().is_terminal();
    let mut width: usize = 0;
    for (c, v) in verses_of(bible, &p) {
        for word in book.chapters[c][v].split_whitespace() {
            if in_place {
                let n = word.chars().count();
                write!(out, "\r{word}{}", " ".repeat(width.saturating_sub(n))).ok();
                out.flush().ok();
                width = n;
            } else {
                w(out, word)?;
            }
            if in_place { std::thread::sleep(word_time(word, o.wpm)); }
        }
    }
    if in_place { w(out, &format!("\r{}", " ".repeat(width)))?; }
    credit(bible, out)
}

/// The app's built-in voices, and any voices the reader added in the app.
fn load_voices(env: &Env) -> Res<Arc<crate::voices::Voices>> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let xdg = |var: &str, dflt: &str| std::env::var_os(var).map(PathBuf::from).or_else(|| home.as_ref().map(|h| h.join(dflt)));
    let (data, cache) = if cfg!(target_os = "macos") {
        (home.as_ref().map(|h| h.join("Library/Application Support")), home.as_ref().map(|h| h.join("Library/Caches")))
    } else {
        (xdg("XDG_DATA_HOME", ".local/share"), xdg("XDG_CACHE_HOME", ".cache"))
    };
    let r = env.resources.as_deref();
    // eSpeak NG's pronunciation data is unpacked in the same place the app uses.
    let espeak = cache.map_or_else(|| std::env::temp_dir().join("bsr-voice"), |c| c.join(&env.identifier).join("voice"));
    let voices = Arc::new(crate::voices::Voices::new(espeak, crate::voices::runtime_candidates(r), crate::voices::desktop_source(r)));
    if !voices.has_source() { return other("The voices aren't installed with this copy of the app."); }
    if let Some(d) = data { crate::addons::Addons::new(d.join(&env.identifier).join("addons")).load_voices(&voices); }
    Ok(voices)
}

/// Say one piece of text and wait until it has been heard. `next` (what follows) is prepared while it plays.
fn say(voices: &Arc<crate::voices::Voices>, text: &str, lang: &str, o: &Opts, next: Vec<String>) -> Res<()> {
    static ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let id = ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let style = crate::speech::Style { rate: o.rate, pitch: 1.0, voice: o.voice.clone().unwrap_or_default() };
    tauri::async_runtime::block_on(voices.speak(id, text, lang, &style, next, |_| {})).map_err(Fail::Other)
}

fn listen(lib: &Library, env: &Env, bible: &Bible, o: &Opts, out: &mut dyn Write) -> Res<()> {
    let reference = o.words.join(" ");
    if reference.trim().is_empty() { return usage("Which passage? For example: bible-speed-reader listen Psalm 23"); }
    let p = parse_passage(&lib.names, bible, &reference)?;
    let voices = load_voices(env)?;
    if voices.list(&bible.lang).is_empty() { return other(format!("There's no voice for the {} in this copy of the app. See: bible-speed-reader voices", bible.abbr)); }
    let book = &bible.books[p.book];
    w(out, &format!("{} ({})", label(bible, &p), bible.abbr))?;
    let all = verses_of(bible, &p);
    for (i, &(c, v)) in all.iter().enumerate() {
        if i > 0 && c != all[i - 1].0 { w(out, "")?; w(out, &format!("{} {}", book.name, c + 1))?; }
        w(out, &format!("{} {}", v + 1, book.chapters[c][v]))?;
        let next = all.iter().skip(i + 1).take(8).map(|&(c2, v2)| book.chapters[c2][v2].clone()).collect();
        say(&voices, &book.chapters[c][v], &bible.lang, o, next)?;
    }
    credit(bible, out)
}

fn speak(env: &Env, o: &Opts, out: &mut dyn Write) -> Res<()> {
    let mut text = o.words.join(" ");
    if text.trim().is_empty() && !io::stdin().is_terminal() {
        io::stdin().read_to_string(&mut text).map_err(|e| Fail::Other(e.to_string()))?;
    }
    if text.trim().is_empty() { return usage("What should be said? For example: bible-speed-reader speak \"In the beginning\""); }
    let lang = o.lang.as_deref().unwrap_or("en");
    let voices = load_voices(env)?;
    if voices.list(lang).is_empty() { return other(format!("There's no voice for \"{lang}\" in this copy of the app. See: bible-speed-reader voices")); }
    // A paragraph at a time, so a long text starts quickly.
    let parts: Vec<&str> = text.split("\n\n").map(str::trim).filter(|t| !t.is_empty()).collect();
    for (i, t) in parts.iter().enumerate() {
        say(&voices, t, lang, o, parts.iter().skip(i + 1).take(8).map(|s| s.to_string()).collect())?;
    }
    let _ = out;
    Ok(())
}

fn voice_list(env: &Env, out: &mut dyn Write) -> Res<()> {
    let voices = load_voices(env)?;
    w(out, "Voices in this app, by language (use the id with --voice):")?;
    for (code, name) in crate::speech::TEXT_LANGS.iter() {
        let list = voices.list(code);
        if list.is_empty() { continue; }
        let ids: Vec<String> = list.iter().map(|v| {
            let (id, name) = (v["id"].as_str().unwrap_or(""), v["name"].as_str().unwrap_or(""));
            if name.is_empty() || name == id { id.to_string() } else { format!("{id} ({name})") }
        }).collect();
        w(out, &format!("{name} ({code}): {}", ids.join(", ")))?;
    }
    Ok(())
}

fn shell(lib: &Library, rest: &[String], out: &mut dyn Write) -> Res<()> {
    let o = parse_opts(rest)?;
    let mut entry = lib.entry(o.tr.as_deref())?;
    let mut bible = lib.open(entry)?;
    let mut notes = o.notes;
    let mut here: Option<(usize, usize)> = None; // book, chapter last read
    w(out, &format!("Bible Speed Reader {}. Reading the {}. Type help for the commands, quit to leave.", env!("CARGO_PKG_VERSION"), bible.abbr))?;
    let stdin = io::stdin();
    loop {
        write!(out, "> ").ok();
        out.flush().ok();
        let mut line = String::new();
        if stdin.lock().read_line(&mut line).unwrap_or(0) == 0 { w(out, "")?; return Ok(()); }
        let line = line.trim();
        let (word, arg) = line.split_once(' ').map_or((line, ""), |(a, b)| (a, b.trim()));
        let result = match word.to_lowercase().as_str() {
            "" => Ok(()),
            "quit" | "q" | "exit" => return Ok(()),
            "help" | "h" | "?" => w(out, SHELL_HELP),
            "list" => list(lib, out),
            "notes" => { notes = arg != "off"; w(out, if notes { "Footnotes on." } else { "Footnotes off." }) }
            "tr" | "translation" => match lib.entry(Some(arg)).and_then(|e| Ok((e, lib.open(e)?))) {
                Ok((e, b)) => { entry = e; bible = b; here = None; w(out, &format!("Reading the {}.", entry.abbr)) }
                Err(e) => Err(e),
            },
            "search" | "s" | "find" => search(lib, &bible, arg, None, o.limit, out),
            "next" | "n" | "previous" | "prev" | "p" => match here {
                None => w(out, "Read a chapter first, for example: John 3"),
                Some((b, c)) => {
                    let forward = word.starts_with('n');
                    let (b, c) = step(&bible, b, c, forward);
                    here = Some((b, c));
                    print_passage(&bible, &Passage { book: b, from: (c, 0), to: (c, bible.books[b].chapters[c].len() - 1) }, notes, out)
                }
            },
            _ => match parse_passage(&lib.names, &bible, line) {
                Ok(p) => { here = Some((p.book, p.to.0)); print_passage(&bible, &p, notes, out) }
                Err(e) => Err(e),
            },
        };
        if let Err(Fail::Usage(m) | Fail::Other(m)) = result { w(out, &m)?; }
    }
}

fn step(bible: &Bible, b: usize, c: usize, forward: bool) -> (usize, usize) {
    if forward {
        if c + 1 < bible.books[b].chapters.len() { (b, c + 1) } else if b + 1 < bible.books.len() { (b + 1, 0) } else { (b, c) }
    } else if c > 0 { (b, c - 1) } else if b > 0 { (b - 1, bible.books[b - 1].chapters.len() - 1) } else { (b, c) }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOOKS_JS: &str = "  ['GEN', 'Genesis', 'gen ge gn'],\n  ['JHN', 'John', 'jn jhn joh'],\n  ['1JN', '1 John', '1jn 1jo'],\n  ['JUD', 'Jude', 'jud jd'],\nexport const SINGLE_CHAPTER = new Set(['OBA', 'PHM', '2JN', '3JN', 'JUD']);\n";

    fn bible() -> Bible {
        let ch = |n: usize, tag: &str| (1..=n).map(|v| format!("{tag} verse {v}")).collect::<Vec<_>>();
        let book = |id: &str, name: &str, chs: Vec<Vec<String>>| Book { single: id == "JUD", id: id.into(), name: name.into(), chapters: chs, notes: HashMap::new() };
        Bible {
            abbr: "T".into(), lang: "en".into(), attribution: None,
            books: vec![
                book("GEN", "Genesis", vec![ch(31, "g1"), ch(25, "g2")]),
                book("JHN", "John", vec![ch(51, "j1"), ch(25, "j2"), ch(36, "j3")]),
                book("1JN", "1 John", vec![ch(10, "a1")]),
                book("JUD", "Jude", vec![ch(25, "u1")]),
            ],
        }
    }

    fn p(r: &str) -> Passage {
        parse_passage(&book_names(BOOKS_JS), &bible(), r).unwrap_or_else(|e| panic!("{r}: {}", match e { Fail::Usage(m) | Fail::Other(m) => m }))
    }

    #[test]
    fn references() {
        assert_eq!(p("John 3:16"), Passage { book: 1, from: (2, 15), to: (2, 15) });
        assert_eq!(p("jn 3:16-18"), Passage { book: 1, from: (2, 15), to: (2, 17) });
        assert_eq!(p("John 3"), Passage { book: 1, from: (2, 0), to: (2, 35) });
        assert_eq!(p("John 2-3"), Passage { book: 1, from: (1, 0), to: (2, 35) });
        assert_eq!(p("Gen 1:30-2:3"), Passage { book: 0, from: (0, 29), to: (1, 2) });
        assert_eq!(p("1 John 1"), Passage { book: 2, from: (0, 0), to: (0, 9) });
        assert_eq!(p("I John 1:2"), Passage { book: 2, from: (0, 1), to: (0, 1) });
        assert_eq!(p("Jude 5"), Passage { book: 3, from: (0, 4), to: (0, 4) });
        assert_eq!(p("Jude 5-7"), Passage { book: 3, from: (0, 4), to: (0, 6) });
        assert_eq!(p("John 3.16"), Passage { book: 1, from: (2, 15), to: (2, 15) });
        assert_eq!(p("John 3:16–99"), Passage { book: 1, from: (2, 15), to: (2, 35) }); // clamped
        assert_eq!(p("Genesis"), Passage { book: 0, from: (0, 0), to: (1, 24) });
        let n = book_names(BOOKS_JS);
        for bad in ["John 9", "John 3:99", "Nothing 1", "John 3:18-16", "John x"] {
            assert!(parse_passage(&n, &bible(), bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn labels_and_output() {
        let b = bible();
        assert_eq!(label(&b, &p("John 3")), "John 3");
        assert_eq!(label(&b, &p("John 3:16-18")), "John 3:16-18");
        assert_eq!(label(&b, &p("Gen 1:30-2:3")), "Genesis 1:30-2:3");
        assert_eq!(label(&b, &p("Jude 5-7")), "Jude 5-7");
        assert_eq!(label(&b, &p("Jude 5")), "Jude 5");
        let mut out = Vec::new();
        print_passage(&b, &p("Gen 1:31-2:1"), false, &mut out).ok();
        assert_eq!(String::from_utf8(out).unwrap(), "Genesis 1:31-2:1 (T)\n31 g1 verse 31\n\nGenesis 2\n1 g2 verse 1\n");
    }

    #[test]
    fn reads_the_apps_own_book_list() {
        let n = book_names(include_str!("../../../../app/js/books.js"));
        assert!(n.english.len() >= 66 && n.english.get("SNG").is_some_and(|s| s == "Song of Solomon"));
        assert_eq!(n.single_chapter, ["OBA", "PHM", "2JN", "3JN", "JUD"]);
        let id = |k: &str| n.keys.iter().find(|(n, _)| *n == norm_book(k)).map(|(_, id)| id.as_str());
        assert_eq!((id("Song of Songs"), id("Song of")), (Some("SNG"), None)); // exact keys; prefixes are resolve_book's job
        assert_eq!((id("1 Cor"), id("Revelation"), id("ps")), (Some("1CO"), Some("REV"), Some("PSA")));
    }

    #[test]
    fn rsvp_timing_and_verses() {
        let b = bible();
        let p = Passage { book: 1, from: (0, 49), to: (1, 1) };
        assert_eq!(verses_of(&b, &p), vec![(0, 49), (0, 50), (1, 0), (1, 1)]);
        let t = |w: &str| word_time(w, 300).as_millis();
        assert_eq!(t("word"), 200);
        assert!(t("word,") > t("word") && t("word.") > t("word,") && t("end.”") == t("end."));
    }

    #[test]
    fn search_folds_accents_and_pointing() {
        assert_eq!(fold("Ἐν ἀρχῇ ἦν ὁ λόγος,"), "εν αρχη ην ο λογοσ");
        assert_eq!(fold("בְּרֵאשִׁ֖ית בָּרָ֣א"), "בראשית ברא");
        assert_eq!(fold("Living  WATER!"), "living water");
        assert_eq!(fold("λόγος"), fold("ΛΟΓΟΣ"));
    }
}
