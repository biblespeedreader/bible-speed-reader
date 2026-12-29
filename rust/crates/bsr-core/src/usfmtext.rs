//! Verse text straight from a Bible's USFM files (eBible.org's *_usfm.zip, unpacked).
//!
//! Why not the verse-per-line file: it leaves out text that sits outside a verse's own line
//! (a chapter's opening words before verse 1, some lines of poetry, closing lines). Here every
//! paragraph of Bible text is kept; only what the publisher marked as something else is left out:
//! headings, notes, cross-references, introductions, alternative verse numbers and figures.
//!
//! Text a chapter has before its verse 1 (Psalm titles, the opening words some Bibles print there)
//! is put at the start of verse 1, and every such piece is reported, so nothing enters unseen.
//! `skip` leaves a chapter's opening text out (an editor's note, e.g. "(to verse 73)").

use std::collections::BTreeSet;
use std::sync::LazyLock;

use regex::Regex;

use crate::books::is_book;
use crate::clean::clean_verse;

/// Paragraph markers whose text is not verse text (headings, titles, introductions, labels).
const NOT_TEXT: &[&str] = &[
    "id", "ide", "h", "h1", "h2", "h3", "toc1", "toc2", "toc3", "toca1", "toca2", "toca3", "rem", "usfm", "sts",
    "mt", "mt1", "mt2", "mt3", "mt4", "mte", "mte1", "mte2", "ms", "ms1", "ms2", "ms3", "mr", "s", "s1", "s2", "s3",
    "s4", "sr", "r", "sp", "cl", "cp", "cd", "qa", "periph", "lit",
    "imt", "imt1", "imt2", "imt3", "is", "is1", "is2", "is3", "ip", "ipi", "im", "imi", "ipq", "imq", "ipr", "iq",
    "iq1", "iq2", "iq3", "ib", "ili", "ili1", "ili2", "iot", "io", "io1", "io2", "io3", "ior", "iex", "ie",
];
/// Paragraph markers that carry Bible text (prose, poetry, lists, closings, Psalm titles).
const TEXT: &[&str] = &[
    "p", "m", "po", "pr", "cls", "pmo", "pm", "pmc", "pmr", "pi", "pi1", "pi2", "pi3", "mi", "nb", "pc", "ph",
    "ph1", "ph2", "ph3", "b", "q", "q1", "q2", "q3", "q4", "qr", "qc", "qm", "qm1", "qm2", "qm3", "qd", "d",
    "li", "li1", "li2", "li3", "li4", "lh", "lf", "lim", "lim1", "lim2", "tr", "pb",
];

static NOTES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)\\(f|fe|x|ef|ex)\s.*?\\(f|fe|x|ef|ex)\*").unwrap());
static NOT_TEXT_SPANS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)\\(va|vp|ca|fig|rq)\s.*?\\(va|vp|ca|fig|rq)\*").unwrap());
static ATTRS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"\|[^\\|]*?(\\\+?[a-z]+\d*\*)"#).unwrap());
static MARKER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\\([a-z]+\d*)(\s|$)").unwrap());
static CHAR_MARK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\\\+?[a-z]+\d*(?:\*|[ ]|$)").unwrap());
static VERSE_NO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\d+)([a-z]?)(?:[\u{200E}\u{200F}\u{061C}]*[-–,][\u{200E}\u{200F}\u{061C}]*\d+[a-z]?)*[\u{200E}\u{200F}\u{061C}]*\s*").unwrap());
static CHAPTER_NO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\d+)").unwrap());

/// No Bible has a chapter or verse numbered above this (Psalm 119 has 176 verses, Psalms 150 chapters).
/// A higher number would make the import allocate that many empty slots (security audit 2026-12-28).
pub const MAX_NUMBER: usize = 200;

#[derive(Debug, Default)]
pub struct UsfmText {
    /// Books in the order met, each with its chapters of verses (cleaned verse text).
    pub books: Vec<(String, Vec<Vec<String>>)>,
    /// Opening text put at the start of verse 1: (book, chapter, text as cleaned).
    pub opening: Vec<(String, usize, String)>,
    /// Opening text left out by `skip`.
    pub skipped: Vec<(String, usize, String)>,
    /// Paragraph markers not in either list (their text is kept as verse text), with counts.
    pub unknown_markers: BTreeSet<String>,
    /// Book ids the app doesn't know: their text is NOT imported, so the caller must report them.
    pub unknown_books: BTreeSet<String>,
    /// Pieces of `drop_tag` text taken out of the verses: (book c:v, text).
    pub dropped: Vec<(String, String)>,
    /// Chapter or verse numbers above MAX_NUMBER, left out: the caller must refuse the import.
    pub refused: Vec<String>,
}

/// Strip character markers, keeping their text ("\add le\add*" -> "le", "\w word|x\w*" -> "word").
fn plain(t: &str) -> String {
    let t = ATTRS.replace_all(t, "$1");
    CHAR_MARK.replace_all(&t, "").into_owned()
}

/// One book's USFM. `drop_tag`: a character style whose text the publisher marks as not verse text
/// (eBible's Hindi IRV prints cross-references inside the verse as \bdit … \bdit*).
pub fn read_book(usfm: &str, lang: &str, skip: &[(String, usize)], drop_tag: Option<&str>, out: &mut UsfmText) {
    let mut t = usfm.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    // Notes go without a trace: a space left behind would split a word in Chinese, Japanese or Thai.
    t = NOTES.replace_all(&t, "").into_owned();
    t = NOT_TEXT_SPANS.replace_all(&t, "").into_owned();
    let drop_re = drop_tag.map(|g| Regex::new(&format!(r"(?s)\\{0}\s(.*?)\\{0}\*", regex::escape(g))).unwrap());

    // Split before every paragraph-level marker (character markers stay inside the text).
    let mut cuts = vec![0];
    for m in MARKER.captures_iter(&t) {
        let name = &m[1];
        let whole = m.get(0).unwrap();
        let before = t[..whole.start()].chars().last();
        if before == Some('+') { continue; }
        if name == "c" || name == "v" || NOT_TEXT.contains(&name) || TEXT.contains(&name) || !is_char_style(name) {
            cuts.push(whole.start());
        }
    }
    cuts.push(t.len());

    let mut book: Option<usize> = None;
    let mut ch = 0usize; // 1-based; 0 = before chapter 1 (introduction)
    let mut verse: Option<usize> = None; // 1-based, in the current chapter
    let mut pending = String::new(); // chapter text before its first verse
    for w in cuts.windows(2) {
        let seg = &t[w[0]..w[1]];
        let Some(m) = MARKER.captures(seg).filter(|m| m.get(0).unwrap().start() == 0) else { continue };
        let name = m[1].to_string();
        let rest = &seg[m.get(0).unwrap().end()..];
        match name.as_str() {
            "id" => {
                let id = rest.split_whitespace().next().unwrap_or("").to_uppercase();
                book = if is_book(&id) {
                    match out.books.iter().position(|(b, _)| *b == id) {
                        Some(i) => Some(i),
                        None => { out.books.push((id, Vec::new())); Some(out.books.len() - 1) }
                    }
                } else {
                    if !id.is_empty() { out.unknown_books.insert(id); }
                    None
                };
                ch = 0; verse = None; pending.clear();
            }
            "c" => {
                ch = CHAPTER_NO.captures(rest.trim_start()).and_then(|c| c[1].parse().ok()).unwrap_or(0);
                if ch > MAX_NUMBER {
                    let id = book.map(|b| out.books[b].0.clone()).unwrap_or_default();
                    out.refused.push(format!("{id} chapter {}", rest.trim().chars().take(20).collect::<String>()));
                    ch = 0;
                }
                verse = None; pending.clear();
            }
            "v" => {
                let (Some(b), true) = (book, ch > 0) else { continue };
                let r = rest.trim_start();
                let Some(vm) = VERSE_NO.captures(r) else { continue };
                let v: usize = vm[1].parse().unwrap_or(0);
                if v == 0 { continue; }
                if v > MAX_NUMBER {
                    out.refused.push(format!("{} {ch}:{}", out.books[b].0, vm[1].chars().take(20).collect::<String>()));
                    continue;
                }
                let id = out.books[b].0.clone();
                let chs = &mut out.books[b].1;
                while chs.len() < ch { chs.push(Vec::new()); }
                let vs = &mut chs[ch - 1];
                while vs.len() < v { vs.push(String::new()); }
                if verse.is_none() && !pending.trim().is_empty() {
                    let text = clean_verse(&plain(&pending), lang);
                    if skip.iter().any(|(sb, sc)| *sb == id && *sc == ch) {
                        out.skipped.push((id.clone(), ch, text));
                    } else if !text.is_empty() {
                        out.opening.push((id.clone(), ch, text));
                        vs[v - 1].push_str(&pending);
                        vs[v - 1].push(' ');
                    }
                }
                pending.clear();
                vs[v - 1].push_str(&r[vm.get(0).unwrap().end()..]);
                vs[v - 1].push(' ');
                verse = Some(v);
            }
            _ if NOT_TEXT.contains(&name.as_str()) => {}
            _ => {
                if !TEXT.contains(&name.as_str()) { out.unknown_markers.insert(name.clone()); }
                let (Some(b), true) = (book, ch > 0) else { continue };
                match verse {
                    Some(v) => { let s = &mut out.books[b].1[ch - 1][v - 1]; s.push_str(rest); s.push(' '); }
                    None => { pending.push_str(rest); pending.push(' '); }
                }
            }
        }
    }
    // Clean every verse of this book (only once all its paragraphs are joined).
    if let Some(b) = book {
        let id = out.books[b].0.clone();
        for (ci, vs) in out.books[b].1.iter_mut().enumerate() {
            for (vi, s) in vs.iter_mut().enumerate() {
                let mut raw = s.clone();
                if let Some(re) = &drop_re {
                    for m in re.captures_iter(&s.clone()) {
                        out.dropped.push((format!("{id} {}:{}", ci + 1, vi + 1), plain(&m[1]).split_whitespace().collect::<Vec<_>>().join(" ")));
                    }
                    raw = re.replace_all(&raw, " ").into_owned();
                }
                *s = clean_verse(&plain(&raw), lang);
            }
        }
    }
}

/// Character styles (kept inline); anything else that isn't c/v is a paragraph marker.
fn is_char_style(name: &str) -> bool {
    const CHAR: &[&str] = &[
        "add", "bk", "dc", "k", "nd", "ord", "pn", "png", "addpn", "qt", "sig", "sls", "tl", "wj", "em", "bd", "it",
        "bdit", "no", "sc", "sup", "w", "wg", "wh", "wa", "rb", "pro", "qs", "qac", "litl", "lik", "liv", "liv1",
        "liv2", "jmp", "fv", "ref", "xt", "th1", "th2", "th3", "th4", "tc1", "tc2", "tc3", "tc4", "thr1", "thr2",
        "tcr1", "tcr2", "tcr3", "tcr4", "va", "vp", "ca", "fig", "rq", "f", "fe", "x", "ef", "ex", "fr", "ft", "fk",
        "fq", "fqa", "fl", "fw", "fp", "fdc", "fm", "xo", "xk", "xq", "xta", "xop", "xot", "xnt", "xdc", "cat",
    ];
    CHAR.contains(&name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(src: &str, lang: &str, skip: &[(String, usize)]) -> UsfmText {
        let mut o = UsfmText::default();
        read_book(src, lang, skip, None, &mut o);
        o
    }

    #[test]
    fn opening_text_goes_to_verse_one_and_is_reported() {
        let src = "\\id PSA\n\\c 72\n\\s1 A heading\n\\m Псалом Асафа.\n\\q1\n\\v 1 Как благ Бог\n\\q2 к Израилю!\n\\v 2 А я\n";
        let o = read(src, "ru", &[]);
        assert_eq!(o.books[0].1[71][0], "Псалом Асафа. Как благ Бог к Израилю!");
        assert_eq!(o.books[0].1[71][1], "А я");
        assert_eq!(o.opening, vec![("PSA".to_string(), 72, "Псалом Асафа.".to_string())]);
    }

    #[test]
    fn notes_headings_and_markers_are_not_verse_text() {
        let src = "\\id ISA\n\\c 22\n\\s1 Quadro\n\\p Il carico della Valle\\x * \\xo 22:0 \\xt Ger. 21.13\\x* della visione.\n\\b\n\\p\n\\v 1 CHE hai ora\\f + \\fr 22:1 \\ft a note\\f*, preguntándo\\add le\\add* \\w word|strong=\"H1\"\\w* \\+w x\\+w*.\n";
        let o = read(src, "it", &[]);
        assert_eq!(o.books[0].1[21][0], "Il carico della Valle della visione. CHE hai ora, preguntándole word x.");
        // A verse range written with a right-to-left mark (Urdu: "\v 6\u{200F}-7") is a range, not text.
        let o = read("\\id 1TH\n\\c 2\n\\p\n\\v 6\u{200F}-7 word\n", "ur", &[]);
        assert_eq!(o.books[0].1[1][5], "word");
        let o = read("\\id GEN\n\\c 14\n\\p\n\\v 14 亚伯兰听见他侄儿\\f + \\fr 14:14 \\ft 原文作弟兄\\f*被掳去，\n", "zh", &[]);
        assert_eq!(o.books[0].1[13][13], "亚伯兰听见他侄儿被掳去，");
    }

    #[test]
    fn skipped_opening_and_lettered_and_bridged_verses() {
        let src = "\\id NEH\n\\c 7\n\\p (to verse 73)\n\\v 1 One.\n\\v 2-3 Two and three.\n\\v 4 Four.\n\\v 4a More.\n";
        let o = read(src, "ar", &[("NEH".to_string(), 7)]);
        assert_eq!(o.books[0].1[6], vec!["One.", "Two and three.", "", "Four. More."]);
        assert_eq!(o.skipped.len(), 1);
        assert!(o.opening.is_empty());
    }

    #[test]
    fn introduction_before_chapter_one_is_left_out() {
        let src = "\\id GEN\n\\mt1 Genesis\n\\ip An introduction.\n\\p Also intro.\n\\c 1\n\\p\n\\v 1 In the beginning\n";
        let o = read(src, "en", &[]);
        assert_eq!(o.books[0].1[0], vec!["In the beginning"]);
        assert!(o.opening.is_empty());
    }

    #[test]
    fn huge_chapter_and_verse_numbers_are_refused() {
        let mut o = UsfmText::default();
        read_book("\\id GEN\n\\c 1\n\\v 1 In the beginning\n\\v 4000000000 x\n\\c 999999999\n\\v 1 y\n", "en", &[], None, &mut o);
        assert_eq!(o.refused.len(), 2, "{:?}", o.refused);
        assert_eq!(o.books[0].1.len(), 1);
        assert_eq!(o.books[0].1[0].len(), 1);
    }

}
