//! Canon data needed by the importers. The UI's `app/js/books.js` holds the same ids, order and
//! Hebrew names; a test checks the two lists stay identical.

/// USFM ids in canonical order: the 66-book Protestant canon, then deuterocanonical/LXX books.
pub const BOOK_IDS: &[&str] = &[
    "GEN", "EXO", "LEV", "NUM", "DEU", "JOS", "JDG", "RUT", "1SA", "2SA", "1KI", "2KI", "1CH", "2CH",
    "EZR", "NEH", "EST", "JOB", "PSA", "PRO", "ECC", "SNG", "ISA", "JER", "LAM", "EZK", "DAN", "HOS",
    "JOL", "AMO", "OBA", "JON", "MIC", "NAM", "HAB", "ZEP", "HAG", "ZEC", "MAL", "MAT", "MRK", "LUK",
    "JHN", "ACT", "ROM", "1CO", "2CO", "GAL", "EPH", "PHP", "COL", "1TH", "2TH", "1TI", "2TI", "TIT",
    "PHM", "HEB", "JAS", "1PE", "2PE", "1JN", "2JN", "3JN", "JUD", "REV",
    "TOB", "JDT", "ESG", "ADE", "WIS", "SIR", "BAR", "LJE", "S3Y", "SUS", "BEL", "1MA", "2MA", "3MA",
    "4MA", "1ES", "MAN", "PS2", "DAG", "2ES",
];

/// Traditional Jewish order of the Tanakh: Torah, Nevi'im, Ketuvim.
pub const TANAKH_ORDER: &[&str] = &[
    "GEN", "EXO", "LEV", "NUM", "DEU", "JOS", "JDG", "1SA", "2SA", "1KI", "2KI", "ISA", "JER", "EZK",
    "HOS", "JOL", "AMO", "OBA", "JON", "MIC", "NAM", "HAB", "ZEP", "HAG", "ZEC", "MAL", "PSA", "PRO",
    "JOB", "SNG", "RUT", "LAM", "ECC", "EST", "DAN", "EZR", "NEH", "1CH", "2CH",
];

pub const HEBREW_NAMES: &[(&str, &str)] = &[
    ("GEN", "בראשית"), ("EXO", "שמות"), ("LEV", "ויקרא"), ("NUM", "במדבר"), ("DEU", "דברים"),
    ("JOS", "יהושע"), ("JDG", "שופטים"), ("1SA", "שמואל א"), ("2SA", "שמואל ב"), ("1KI", "מלכים א"),
    ("2KI", "מלכים ב"), ("ISA", "ישעיהו"), ("JER", "ירמיהו"), ("EZK", "יחזקאל"), ("HOS", "הושע"),
    ("JOL", "יואל"), ("AMO", "עמוס"), ("OBA", "עובדיה"), ("JON", "יונה"), ("MIC", "מיכה"),
    ("NAM", "נחום"), ("HAB", "חבקוק"), ("ZEP", "צפניה"), ("HAG", "חגי"), ("ZEC", "זכריה"),
    ("MAL", "מלאכי"), ("PSA", "תהלים"), ("PRO", "משלי"), ("JOB", "איוב"), ("SNG", "שיר השירים"),
    ("RUT", "רות"), ("LAM", "איכה"), ("ECC", "קהלת"), ("EST", "אסתר"), ("DAN", "דניאל"),
    ("EZR", "עזרא"), ("NEH", "נחמיה"), ("1CH", "דברי הימים א"), ("2CH", "דברי הימים ב"),
];

/// eBible VPL codes that differ from USFM ids.
pub const VPL_TO_USFM: &[(&str, &str)] = &[
    ("SOL", "SNG"), ("EZE", "EZK"), ("JOE", "JOL"), ("NAH", "NAM"), ("MAR", "MRK"), ("JOH", "JHN"),
    ("PHI", "PHP"), ("JAM", "JAS"), ("1JO", "1JN"), ("2JO", "2JN"), ("3JO", "3JN"),
    ("EPJ", "LJE"), ("PRM", "MAN"), ("DNG", "DAG"),
];

pub fn is_book(id: &str) -> bool {
    BOOK_IDS.contains(&id)
}

pub fn hebrew_name(id: &str) -> Option<&'static str> {
    HEBREW_NAMES.iter().find(|(k, _)| *k == id).map(|(_, v)| *v)
}

pub fn usfm_for_vpl(code: &str) -> &str {
    VPL_TO_USFM.iter().find(|(k, _)| *k == code).map(|(_, v)| *v).unwrap_or(code)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Keep this list and the UI's book list identical.
    #[test]
    fn matches_app_books_js() {
        let js = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../app/js/books.js")).unwrap();
        let book_re = regex::Regex::new(r"(?m)^  \['([0-9A-Z]{3})', '").unwrap();
        let js_ids: Vec<&str> = book_re.captures_iter(&js).map(|c| c.get(1).unwrap().as_str()).collect();
        assert_eq!(js_ids, BOOK_IDS);
        for (id, name) in HEBREW_NAMES {
            assert!(js.contains(&format!("{}: '{name}'", if id.starts_with(char::is_numeric) { format!("'{id}'") } else { id.to_string() })), "{id}");
        }
        let order = js.split("TANAKH_ORDER = [").nth(1).unwrap().split("];").next().unwrap();
        let js_order: Vec<&str> = regex::Regex::new(r"'([0-9A-Z]{3})'").unwrap().captures_iter(order).map(|c| c.get(1).unwrap().as_str()).collect();
        assert_eq!(js_order, TANAKH_ORDER);
    }
}
