//! Text cleanup for RSVP: leaves only words and their attached punctuation.
//! Every rule is a *display* change (markers, sigla, layout), never a change of wording.
//! Port of `tools/clean-text.js`; the tests are the same cases.

use std::sync::LazyLock;

use regex::Regex;

static SIGLA: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[⸀⸁⸂⸃⸄⸅⟦⟧\[\]{}]").unwrap());
static OTHER_VERSE_NO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[\d+:\d+[a-z]?\]\s*").unwrap());
static MARKUP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"‘p\s*/’|‘/book’").unwrap());
static SPACE_PUNCT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+([,.;:·?!])").unwrap());
static DASH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+([—–])\s*").unwrap());
static SPACES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").unwrap());
static KETIV_QERE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\*(\S+)\s+\(([^)]*)\)").unwrap());

/// Rules shared by every language.
pub fn clean_common(t: &str) -> String {
    // JavaScript's \s counts U+FEFF (a byte-order mark inside the text) as a space; Rust's doesn't.
    let t = t.replace('\u{feff}', " ");
    let t = MARKUP.replace_all(&t, " ");
    // "[32:1]": the other numbering's verse number (eBible's Luther 1912), not text.
    let t = OTHER_VERSE_NO.replace_all(&t, " ");
    let t = t.replace('¶', " ");
    let t = SIGLA.replace_all(&t, "");
    let t = SPACE_PUNCT.replace_all(&t, "$1");
    let t = DASH.replace_all(&t, "$1 ");
    SPACES.replace_all(&t, " ").trim().to_string()
}

/// Masoretic text: qere replaces ketiv, written-not-read words dropped, layout marks removed.
pub fn clean_hebrew(t: &str) -> String {
    let t = t.replace('\u{feff}', " ");
    let t = KETIV_QERE.replace_all(&t, "$2");
    let t: String = t.chars().filter(|c| !matches!(c, '*' | '(' | ')')).collect();
    let t = t
        .split_whitespace()
        .filter(|w| !matches!(*w, "ס" | "פ" | "׀" | "׆"))
        .collect::<Vec<_>>()
        .join(" ");
    clean_common(&t)
}

pub fn clean_verse(t: &str, lang: &str) -> String {
    if lang == "he" || lang == "hbo" { clean_hebrew(t) } else { clean_common(t) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_cases_as_javascript() {
        assert_eq!(clean_verse("¶ And God saw the light, that [it was] good", "en"), "And God saw the light, that it was good");
        assert_eq!(clean_verse("son of Jerubbesheth ? Was it", "en"), "son of Jerubbesheth? Was it");
        assert_eq!(clean_verse("curse the day — those prepared", "en"), "curse the day— those prepared");
        assert_eq!(clean_verse("εἶπεν πρὸς αὐτόν · Ἄφες", "grc"), "εἶπεν πρὸς αὐτόν· Ἄφες");
        assert_eq!(clean_verse("ἐν τῷ ἱερῷ ⸀εὐλογοῦντες τὸν ⸀θεόν ‘p /’ ‘/book’", "grc"), "ἐν τῷ ἱερῷ εὐλογοῦντες τὸν θεόν");
        assert_eq!(clean_verse("⟦καὶ ἐπορεύθη ⸂ὁ πειράζων⸃", "grc"), "καὶ ἐπορεύθη ὁ πειράζων");
        assert_eq!(clean_verse("וְהָיָה *וְהָיָה (וְהָי֣וּ ׀) גְּבוּל", "he"), "וְהָיָה וְהָי֣וּ גְּבוּל");
        assert_eq!(clean_verse("כִּ֥י *אִם () גֹאֵ֖ל", "he"), "כִּ֥י גֹאֵ֖ל");
        assert_eq!(clean_verse("הַמָּֽיִם׃ ס", "he"), "הַמָּֽיִם׃");
        assert_eq!(clean_verse("אֶל ׀ פְּנֵי פ", "he"), "אֶל פְּנֵי");
        assert_eq!(clean_verse("סְדֹ֔ם פְּנֵי", "he"), "סְדֹ֔ם פְּנֵי");
        assert_eq!(clean_verse("[32:1] Des Morgens aber stand Laban", "de"), "Des Morgens aber stand Laban");
        assert_eq!(clean_verse("Jesus} Cristo { seja", "pt"), "Jesus Cristo seja");
        assert_eq!(clean_verse("in Egypte.\u{feff}", "nl"), "in Egypte.");
    }
}
