//! eBible.org "verse per line" importer (`GEN 1:1 In the beginning ...`). Port of
//! `tools/import-vpl.js`. Lettered verses (Septuagint `PRO 24:22a`) are appended to their base verse.

use std::collections::BTreeSet;
use std::sync::LazyLock;

use regex::Regex;
use serde_json::{json, Map, Value};

use crate::books::{hebrew_name, is_book, usfm_for_vpl, TANAKH_ORDER};
use crate::clean::clean_verse;

/// Starts like a verse line: one that then can't be read stops the import (never drop text quietly).
static LOOKS_LIKE_VERSE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\S{3}\s+\d+:\d+").unwrap());
static LINE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\S+)\s+(\d+):(\d+)([a-z]*)[\u{200e}\u{200f}\u{61c}]*\s(.*)$").unwrap());

pub const MODIFICATIONS: &str = "Verse text only. Verse numbers, notes, headings, paragraph markers and text-critical signs removed for word-by-word display; wording unchanged.";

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
}

pub struct Imported {
    pub meta: Value,
    pub content: Value,
    pub verses: usize,
    pub empty_slots: usize,
    pub skipped_codes: BTreeSet<String>,
    /// Lines that start like a verse but couldn't be read (the first 40 characters of each).
    pub unread: Vec<String>,
}

pub fn import_vpl(text: &str, o: &ImportOptions) -> Imported {
    // Book order as first seen in the source; chapters/verses as nested vectors.
    let mut books: Vec<(String, Vec<Vec<String>>)> = Vec::new();
    let mut skipped = BTreeSet::new();
    let mut verses = 0;
    let mut unread = Vec::new();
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
        let (Ok(c), Ok(v)) = (m[2].parse::<usize>(), m[3].parse::<usize>()) else { continue };
        if c == 0 || v == 0 || c > 200 || v > 300 {
            continue;
        }
        let (c, v) = (c - 1, v - 1);
        let text = clean_verse(&m[5], &o.lang);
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
    meta.insert("modifications".into(), json!(MODIFICATIONS));

    Imported { meta: Value::Object(meta), content, verses, empty_slots, skipped_codes: skipped, unread }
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
}
