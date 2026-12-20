//! Official footnotes from USFM sources (eBible.org `*_usfm.zip`, unzipped), attached to an
//! imported text as `books[i].footnotes = [[chapter, verse, "note"], …]` (printed numbers).
//!
//! The verse text itself is never changed: footnotes are kept beside it, and the UI shows them in
//! Book Mode. Each note is placed by the `\c` and `\v` markers that precede it in the source.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use regex::Regex;
use serde_json::{json, Value};

static NOTE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)\\f\s.*?\\f\*").unwrap());
static MARKER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\\\+?[a-z]+\d*\*?").unwrap());
static TOKEN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\\id\s+([0-9A-Z]{3})|\\c\s+(\d+)|\\v\s+(\d+)|\\f\s").unwrap());
/// The `\fr` reference at the start of a note (e.g. `1:3`, `6.2`): a label, not part of the text.
static FR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\\f\s+\S+\s*(\\fr\s+[^\\]*)?").unwrap());

pub const MAX_NOTE_LEN: usize = 2_000;

/// One footnote: book id, printed chapter and verse, plain text.
#[derive(Debug, Clone, PartialEq)]
pub struct Footnote {
    pub book: String,
    pub chapter: u32,
    pub verse: u32,
    pub text: String,
}

/// Plain text of one `\f … \f*` note: markers removed, whitespace collapsed.
pub fn note_text(raw: &str) -> String {
    let body = FR.replace(raw, "");
    let body = body.strip_suffix("\\f*").unwrap_or(&body);
    let plain = MARKER.replace_all(body, "");
    let mut out = plain.split_whitespace().collect::<Vec<_>>().join(" ");
    if out.len() > MAX_NOTE_LEN {
        let mut cut = MAX_NOTE_LEN;
        while !out.is_char_boundary(cut) {
            cut -= 1;
        }
        out.truncate(cut);
        out.push('…');
    }
    out
}

/// All footnotes in one USFM file, in order.
pub fn footnotes(usfm: &str) -> Vec<Footnote> {
    let (mut book, mut chapter, mut verse) = (String::new(), 0u32, 0u32);
    let mut out = Vec::new();
    for t in TOKEN.captures_iter(usfm) {
        if let Some(id) = t.get(1) {
            (book, chapter, verse) = (id.as_str().to_string(), 0, 0);
        } else if let Some(c) = t.get(2) {
            (chapter, verse) = (c.as_str().parse().unwrap_or(0), 0);
        } else if let Some(v) = t.get(3) {
            verse = v.as_str().parse().unwrap_or(0);
        } else {
            let start = t.get(0).unwrap().start();
            let Some(m) = NOTE.find_at(usfm, start) else { continue };
            if m.start() != start || book.is_empty() || chapter == 0 {
                continue; // book introduction notes: not attached to the text
            }
            let mut text = note_text(m.as_str());
            if text.is_empty() {
                continue;
            }
            // Before verse 1 (e.g. a psalm's title): shown on verse 1, labelled.
            let v = if verse == 0 {
                text = format!("On the title: {text}");
                1
            } else {
                verse
            };
            out.push(Footnote { book: book.clone(), chapter, verse: v, text });
        }
    }
    out
}

#[derive(Debug, Default)]
pub struct Attached {
    pub attached: usize,
    /// Notes whose verse isn't in the text (e.g. books or verses the import left out).
    pub unplaced: usize,
}

/// Replace each book's `footnotes` in `content` (`{books:[{id, chapters, start?}]}`) with these.
pub fn attach(content: &mut Value, notes: &[Footnote]) -> Attached {
    let mut by_book: BTreeMap<&str, Vec<&Footnote>> = BTreeMap::new();
    for n in notes {
        by_book.entry(n.book.as_str()).or_default().push(n);
    }
    let mut r = Attached::default();
    let placed: usize = by_book.values().map(Vec::len).sum();
    let Some(books) = content["books"].as_array_mut() else { return Attached { attached: 0, unplaced: placed } };
    for b in books.iter_mut() {
        let id = b["id"].as_str().unwrap_or_default().to_string();
        let start_c = b["start"]["chapter"].as_u64().unwrap_or(1) as u32;
        let start_v = b["start"]["verse"].as_u64().unwrap_or(1) as u32;
        let chapters = b["chapters"].as_array().map(|c| c.iter().map(|v| v.as_array().map_or(0, Vec::len)).collect::<Vec<_>>()).unwrap_or_default();
        let exists = |c: u32, v: u32| {
            let ci = c.checked_sub(start_c)? as usize;
            let vi = (v as usize).checked_sub(1 + if ci == 0 { start_v as usize - 1 } else { 0 })?;
            (vi < *chapters.get(ci)?).then_some(())
        };
        let mut list = Vec::new();
        for n in by_book.remove(id.as_str()).unwrap_or_default() {
            if exists(n.chapter, n.verse).is_some() {
                list.push(json!([n.chapter, n.verse, n.text]));
            } else {
                r.unplaced += 1;
            }
        }
        r.attached += list.len();
        let obj = b.as_object_mut().unwrap();
        if list.is_empty() {
            obj.remove("footnotes");
        } else {
            obj.insert("footnotes".into(), Value::Array(list));
        }
    }
    r.unplaced += by_book.values().map(Vec::len).sum::<usize>();
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "\\id GEN Genesis\n\\h Genesis\n\\ip Intro.\\f + \\fr 0 \\ft intro note\\f*\n\\c 1\n\\p\n\
        \\v 1 In the beginning.\n\\v 3 And God said, \u{201c}Let there be light.\u{201d}\\f + \\fr 1:3 \\ft Cited in 2 Corinthians 4:6\\f* And there was light.\n\
        \\c 2\n\\d A Psalm.\\f + \\fr 2:0 \\ft A song\\f*\n\\v 4 the \\+nd LORD\\+nd* God.\\f + \\fr 2.4 \\ft the \\+nd LORD\\+nd*: or, \\+nd JEHOVAH\\+nd*\\f*\n";

    #[test]
    fn extracts_notes_by_position() {
        let n = footnotes(SAMPLE);
        assert_eq!(n, vec![
            Footnote { book: "GEN".into(), chapter: 1, verse: 3, text: "Cited in 2 Corinthians 4:6".into() },
            Footnote { book: "GEN".into(), chapter: 2, verse: 1, text: "On the title: A song".into() },
            Footnote { book: "GEN".into(), chapter: 2, verse: 4, text: "the LORD: or, JEHOVAH".into() },
        ]);
    }

    #[test]
    fn attaches_without_touching_verses() {
        let mut content = json!({"books": [{"id": "GEN", "chapters": [["a", "b", "c"], ["d", "e", "f", "g"]]}]});
        let before = content["books"][0]["chapters"].clone();
        let mut notes = footnotes(SAMPLE);
        notes.push(Footnote { book: "GEN".into(), chapter: 9, verse: 1, text: "missing chapter".into() });
        notes.push(Footnote { book: "TOB".into(), chapter: 1, verse: 1, text: "missing book".into() });
        let r = attach(&mut content, &notes);
        assert_eq!((r.attached, r.unplaced), (3, 2));
        assert_eq!(content["books"][0]["chapters"], before);
        assert_eq!(content["books"][0]["footnotes"], json!([[1, 3, "Cited in 2 Corinthians 4:6"], [2, 1, "On the title: A song"], [2, 4, "the LORD: or, JEHOVAH"]]));
        // Re-running replaces rather than duplicates; no notes removes the field.
        attach(&mut content, &notes);
        assert_eq!(content["books"][0]["footnotes"].as_array().unwrap().len(), 3);
        attach(&mut content, &[]);
        assert!(content["books"][0].get("footnotes").is_none());
    }

    #[test]
    fn long_notes_are_capped() {
        let raw = format!("\\f + \\fr 1:1 \\ft {}\\f*", "é".repeat(3000));
        let t = note_text(&raw);
        assert!(t.len() <= MAX_NOTE_LEN + '…'.len_utf8() && t.ends_with('…'));
    }
}
