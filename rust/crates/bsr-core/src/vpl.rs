//! eBible.org "verse per line" importer (`GEN 1:1 In the beginning ...`). Port of
//! `tools/import-vpl.js`. Lettered verses (Septuagint `PRO 24:22a`) are appended to their base verse.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::LazyLock;

use regex::Regex;
use serde_json::{json, Map, Value};

use crate::books::{hebrew_name, is_book, usfm_for_vpl, BOOK_IDS, TANAKH_ORDER};
use crate::clean::clean_verse;

/// Starts like a verse line: one that then can't be read stops the import (never drop text quietly).
static LOOKS_LIKE_VERSE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\S{3}\s+\d+:\d+").unwrap());
static LINE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\S+)\s+(\d+):(\d+)([a-z]*)[\u{200e}\u{200f}\u{61c}]*\s(.*)$").unwrap());

pub const MODIFICATIONS: &str = "Verse text only. Verse numbers, notes, headings, paragraph markers and text-critical signs removed for word-by-word display; wording unchanged.";
pub const VERBATIM_MODIFICATIONS: &str = "Verse text only, every word and punctuation mark as published. Verse numbers, notes, headings and paragraph breaks are not shown, for word-by-word display.";

static BRACE_NOTE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\{[^}]*\}").unwrap());
static NOTE_MARKS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[*+]+").unwrap());
static SPACES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").unwrap());
static USFM_ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^\\id\s+(\S+)").unwrap());
static CV_START: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\\[cv]\s+\d").unwrap());
static C_LINE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\\c\s+(\d+)").unwrap());
static V_LINE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\\v\s+(\d+)").unwrap());
static INNER_MARK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\\[a-z]+\d*\*?").unwrap());

/// JavaScript's \s also matches U+FEFF; Rust's doesn't (see clean.rs). Spaces collapsed as in the JS tools.
fn collapse(t: &str) -> String {
    SPACES.replace_all(&t.replace('\u{feff}', " "), " ").into_owned()
}

/// 'ot' for Genesis–Malachi, 'nt' for Matthew–Revelation, '' otherwise (the Apocrypha).
pub fn testament_of(id: &str) -> &'static str {
    let (Some(i), Some(mat)) = (BOOK_IDS.iter().position(|b| *b == id), BOOK_IDS.iter().position(|b| *b == "MAT")) else { return "" };
    if i >= mat && i < mat + 27 { "nt" } else if i < 39 { "ot" } else { "" }
}

/// Each book's name in the Bible's own language, from its USFM files (\toc2, the short name, or \h
/// when \toc2 is an abbreviation; `name_tag` picks the line instead). Port of import-vpl.js --usfm-names.
pub fn usfm_book_names(files: &[String], name_tag: Option<&str>) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for t in files {
        let tag = |k: &str| -> Option<String> {
            Regex::new(&format!(r"(?m)^\\{}\s+(.+)$", regex::escape(k))).ok()?
                .captures(t).map(|c| c[1].replace('\u{200b}', "").trim_matches(|x: char| x.is_whitespace() || x == '\u{feff}').to_string())
        };
        let id = USFM_ID.captures(t).map(|c| c[1].to_string());
        let (toc2, h, toc1) = (tag("toc2"), tag("h"), tag("toc1"));
        // toc2 is meant to be a short name, but some sources put an abbreviation there ("യോഹ.", "Gi").
        // (Lengths and positions in UTF-16 units, as in JavaScript.)
        let abbreviated = match (&toc2, &h) {
            (Some(s), Some(hh)) => {
                let (s16, h16): (Vec<u16>, Vec<u16>) = (s.encode_utf16().collect(), hh.encode_utf16().collect());
                s.ends_with('.') || (hh.to_lowercase().starts_with(&s.to_lowercase()) && h16.len() > s16.len() && h16[s16.len()] != u16::from(b' '))
            }
            _ => false,
        };
        let mut name = match name_tag {
            Some(k) => tag(k),
            None if abbreviated => h.clone(),
            None => toc2.clone().or_else(|| h.clone()),
        };
        if let (None, true, Some(n), Some(t1)) = (name_tag, abbreviated, name.clone(), &toc1) {
            if n == n.to_uppercase() && *t1 != t1.to_uppercase() && t1.encode_utf16().count() <= n.encode_utf16().count() + 4 {
                name = Some(t1.clone());
            }
        }
        if let (Some(id), Some(name)) = (id, name) {
            if !name.is_empty() && is_book(&id) { out.insert(id, name); }
        }
    }
    out
}

/// What the USFM marks with \TAG … \TAG*, by "BOOK c:v" (import-vpl.js --drop-usfm-tag).
pub fn usfm_tag_pieces(files: &[String], tag: &str) -> HashMap<String, Vec<String>> {
    let tag: String = tag.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    let piece = Regex::new(&format!(r"(?s)\\{tag}\s(.*?)\\{tag}\*")).unwrap();
    let mut out: HashMap<String, Vec<String>> = HashMap::new();
    for t in files {
        let id = USFM_ID.captures(t).map(|c| c[1].to_string()).unwrap_or_default();
        let mut c = 0usize;
        let mut cuts: Vec<usize> = CV_START.find_iter(t).map(|m| m.start()).collect();
        cuts.insert(0, 0);
        cuts.dedup();
        for (k, &start) in cuts.iter().enumerate() {
            let part = &t[start..cuts.get(k + 1).copied().unwrap_or(t.len())];
            if let Some(cm) = C_LINE.captures(part) { c = cm[1].parse().unwrap_or(0); continue; }
            let Some(vm) = V_LINE.captures(part) else { continue };
            let v: usize = vm[1].parse().unwrap_or(0);
            for m in piece.captures_iter(part) {
                let text = collapse(&INNER_MARK.replace_all(&m[1], " ")).trim().to_string();
                if text.is_empty() { continue; }
                out.entry(format!("{id} {c}:{v}")).or_default().push(text);
            }
        }
    }
    out
}

#[derive(Debug, Default, Clone)]
pub struct ImportOptions {
    pub id: String,
    pub name: String,
    pub abbr: Option<String>,
    pub lang: String,
    pub dir: String,
    pub license: String,
    pub source: Option<String>,
    pub attribution: Option<String>,
    pub tanakh_order: bool,
    pub hebrew_names: bool,
    /// Keep every character (spacing normalized only), for licences that forbid changes.
    pub verbatim: bool,
    /// Translator notes inside the verse as "{ … }" with * and + markers (eBible's Danish 1907/1931).
    pub brace_notes: bool,
    /// "nt" or "ot": only that part.
    pub testament: Option<String>,
    /// Book names in the Bible's own language (usfm_book_names).
    pub book_names: BTreeMap<String, String>,
    /// Pieces to leave out of their verses (usfm_tag_pieces); each must be found.
    pub drop_pieces: HashMap<String, Vec<String>>,
}

pub struct Imported {
    pub meta: Value,
    pub content: Value,
    pub verses: usize,
    pub empty_slots: usize,
    pub skipped_codes: BTreeSet<String>,
    /// Lines that start like a verse but couldn't be read (the first 40 characters of each).
    pub unread: Vec<String>,
    /// drop_pieces not found in their verse ("BOOK c:v piece"): the caller must refuse the import.
    pub not_dropped: Vec<String>,
}

pub fn import_vpl(text: &str, o: &ImportOptions) -> Imported {
    // Book order as first seen in the source; chapters/verses as nested vectors.
    let mut books: Vec<(String, Vec<Vec<String>>)> = Vec::new();
    let mut skipped = BTreeSet::new();
    let mut verses = 0;
    let mut unread = Vec::new();
    let mut not_dropped = Vec::new();
    for line in text.lines() {
        let Some(m) = LINE.captures(line) else {
            if LOOKS_LIKE_VERSE.is_match(line) { unread.push(line.chars().take(40).collect()); }
            continue;
        };
        let id = usfm_for_vpl(&m[1]).to_string();
        if !is_book(&id) {
            skipped.insert(m[1].to_string());
            continue;
        }
        if let Some(t) = &o.testament {
            if testament_of(&id) != t { continue; }
        }
        let (Ok(c), Ok(v)) = (m[2].parse::<usize>(), m[3].parse::<usize>()) else { continue };
        if c == 0 || v == 0 || c > 200 || v > 300 {
            continue;
        }
        let mut raw = m[5].to_string();
        for p in o.drop_pieces.get(&format!("{id} {c}:{v}")).into_iter().flatten() {
            let flat = collapse(&raw);
            if !flat.contains(p.as_str()) {
                not_dropped.push(format!("{id} {c}:{v} {}", p.chars().take(30).collect::<String>()));
                continue;
            }
            raw = flat.replacen(p.as_str(), " ", 1);
        }
        if o.brace_notes {
            raw = NOTE_MARKS.replace_all(&BRACE_NOTE.replace_all(&raw, " "), "").into_owned();
        }
        let (c, v) = (c - 1, v - 1);
        let text = if o.verbatim { collapse(&raw).trim().to_string() } else { clean_verse(&raw, &o.lang) };
        let idx = match books.iter().position(|(b, _)| *b == id) {
            Some(i) => i,
            None => {
                books.push((id.clone(), Vec::new()));
                books.len() - 1
            }
        };
        let chs = &mut books[idx].1;
        while chs.len() <= c {
            chs.push(Vec::new());
        }
        while chs[c].len() < v {
            chs[c].push(String::new()); // keep numbering aligned if a verse is absent
        }
        if !m[4].is_empty() && chs[c].len() > v && !chs[c][v].is_empty() {
            chs[c][v] = format!("{} {}", chs[c][v], text);
        } else if chs[c].len() > v {
            chs[c][v] = text;
            verses += 1;
        } else {
            chs[c].push(text);
            verses += 1;
        }
    }

    if o.tanakh_order {
        books.sort_by_key(|(id, _)| TANAKH_ORDER.iter().position(|t| t == id).unwrap_or(usize::MAX));
    }

    let empty_slots = books.iter().flat_map(|(_, c)| c.iter().flatten()).filter(|v| v.is_empty()).count();
    let content = json!({
        "books": books.into_iter().map(|(id, chapters)| {
            let mut b = Map::new();
            if o.hebrew_names {
                if let Some(n) = hebrew_name(&id) { b.insert("name".into(), json!(n)); }
            }
            if let Some(n) = o.book_names.get(&id) { b.insert("name".into(), json!(n)); }
            b.insert("id".into(), json!(id));
            b.insert("chapters".into(), json!(chapters));
            Value::Object(b)
        }).collect::<Vec<_>>(),
    });

    let mut meta = Map::new();
    meta.insert("id".into(), json!(o.id));
    meta.insert("name".into(), json!(o.name));
    meta.insert("abbr".into(), json!(o.abbr.clone().unwrap_or_else(|| o.id.to_uppercase())));
    meta.insert("lang".into(), json!(o.lang));
    meta.insert("dir".into(), json!(o.dir));
    meta.insert("license".into(), json!(o.license));
    // Absent optional fields are omitted entirely, as JSON.stringify drops `undefined`.
    if let Some(s) = &o.source { meta.insert("source".into(), json!(s)); }
    if let Some(a) = &o.attribution { meta.insert("attribution".into(), json!(a)); }
    let modifications = if o.verbatim {
        VERBATIM_MODIFICATIONS.to_string()
    } else {
        let base = if o.brace_notes { MODIFICATIONS.replacen("notes,", "notes (and their markers),", 1) } else { MODIFICATIONS.to_string() };
        match o.testament.as_deref() {
            Some(t) => format!("{base} {} Testament only.", if t == "nt" { "New" } else { "Old" }),
            None => base,
        }
    };
    meta.insert("modifications".into(), json!(modifications));

    Imported { meta: Value::Object(meta), content, verses, empty_slots, skipped_codes: skipped, unread, not_dropped }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imports_cleans_and_merges_lettered_verses() {
        let src = "GEN 1:1 ¶ In the beginning\nGEN 1:3 [And] light\nPRO 24:22 First part.\nPRO 24:22a Added part.\nSOL 1:1 Song\nXYZ 1:1 skip\n";
        let o = ImportOptions { id: "t".into(), name: "T".into(), lang: "en".into(), dir: "ltr".into(), license: "PD".into(), ..Default::default() };
        let r = import_vpl(src, &o);
        assert_eq!(r.verses, 4);
        assert_eq!(r.empty_slots, 22); // GEN 1:2 plus PRO 24:1-21
        assert!(r.skipped_codes.contains("XYZ"));
        let books = r.content["books"].as_array().unwrap();
        assert_eq!(books[0]["chapters"][0], json!(["In the beginning", "", "And light"]));
        assert_eq!(books[1]["chapters"][23][21], json!("First part. Added part."));
        assert_eq!(books[2]["id"], "SNG");
        assert!(r.meta.get("source").is_none());
        assert_eq!(r.meta["abbr"], "T");
    }

    #[test]
    fn tanakh_order_and_hebrew_names() {
        let src = "RUT 1:1 a\nGEN 1:1 b\nPSA 1:1 c\n";
        let o = ImportOptions { id: "w".into(), name: "W".into(), lang: "he".into(), dir: "rtl".into(), license: "PD".into(), tanakh_order: true, hebrew_names: true, ..Default::default() };
        let ids: Vec<_> = import_vpl(src, &o).content["books"].as_array().unwrap().iter().map(|b| (b["id"].as_str().unwrap().to_string(), b["name"].as_str().unwrap().to_string())).collect();
        assert_eq!(ids, vec![("GEN".into(), "בראשית".into()), ("PSA".into(), "תהלים".into()), ("RUT".into(), "רות".into())]);
    }

    #[test]
    fn options_ported_from_the_javascript_importer() {
        let base = ImportOptions { id: "t".into(), name: "T".into(), lang: "en".into(), dir: "ltr".into(), license: "PD".into(), ..Default::default() };
        let src = "GEN 1:1 ¶ In the {note} begin*ning+ [it]\nMAT 1:1 The book\n";
        // --verbatim: every character kept, spacing only.
        let r = import_vpl(src, &ImportOptions { verbatim: true, ..base.clone() });
        assert_eq!(r.content["books"][0]["chapters"][0][0], json!("¶ In the {note} begin*ning+ [it]"));
        assert_eq!(r.meta["modifications"], json!(VERBATIM_MODIFICATIONS));
        // --brace-notes: { … } and the * + markers go.
        let r = import_vpl(src, &ImportOptions { brace_notes: true, ..base.clone() });
        assert_eq!(r.content["books"][0]["chapters"][0][0], json!("In the beginning it"));
        assert!(r.meta["modifications"].as_str().unwrap().contains("notes (and their markers),"));
        // --testament nt: Matthew only, and said so.
        let r = import_vpl(src, &ImportOptions { testament: Some("nt".into()), ..base.clone() });
        assert_eq!(r.content["books"].as_array().unwrap().len(), 1);
        assert!(r.meta["modifications"].as_str().unwrap().ends_with(" New Testament only."));
        // --usfm-names: \toc2, or \h when \toc2 is an abbreviation; a byte-order mark trimmed.
        let usfm = vec!["\\id GEN\n\\h Genesis\n\\toc2 Gen.\n".to_string(), "\\id MAT\n\\h \u{feff}Matthew\n".to_string()];
        let names = usfm_book_names(&usfm, None);
        assert_eq!(names.get("GEN").map(String::as_str), Some("Genesis"));
        assert_eq!(names.get("MAT").map(String::as_str), Some("Matthew"));
        // --drop-usfm-tag: the marked piece leaves its verse; one not found is reported.
        let pieces = usfm_tag_pieces(&["\\id GEN\n\\c 1\n\\v 1 In the \\bdit (Heb 1:10)\\bdit* beginning\n".to_string()], "bdit");
        let r = import_vpl("GEN 1:1 In the (Heb 1:10) beginning\n", &ImportOptions { drop_pieces: pieces.clone(), ..base.clone() });
        assert_eq!(r.content["books"][0]["chapters"][0][0], json!("In the beginning"));
        let r = import_vpl("GEN 1:1 In the beginning\n", &ImportOptions { drop_pieces: pieces, ..base });
        assert_eq!(r.not_dropped.len(), 1);
    }

}
