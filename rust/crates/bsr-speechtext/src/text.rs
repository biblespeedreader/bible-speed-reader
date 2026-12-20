//! Preparing verse text for the voices.
//!
//! * **Hebrew (WLC):** the text is fully pointed and carries the cantillation accents.
//!   [`hebrew_piper`] reads the pointing itself (modern Israeli pronunciation, stress from the
//!   accents) and gives the Hebrew voice its phonemes, piece by piece up to each pause.
//! * **The divine name** יהוה is read as *Adonai*, or *Elohim* where it's pointed that way
//!   (after אֲדֹנָי), as is traditional.
//! * **Greek:** the Greek voice reads modern Greek, so the polytonic text goes to it in monotonic
//!   spelling ([`greek_monotonic`]).

use unicode_normalization::UnicodeNormalization;

// ---------- Hebrew ----------

const MAQAF: char = '\u{05BE}';
const PASEQ: char = '\u{05C0}';
const SOF_PASUQ: char = '\u{05C3}';
const ETNAHTA: char = '\u{0591}';
const METEG: char = '\u{05BD}';
const DAGESH: char = '\u{05BC}';
const SHIN_DOT: char = '\u{05C1}';
const SIN_DOT: char = '\u{05C2}';

fn is_accent(c: char) -> bool {
    ('\u{0591}'..='\u{05AF}').contains(&c)
}
/// Accents written at the start or end of a word whatever its stress: not stress marks.
fn is_pre_or_postpositive(c: char) -> bool {
    matches!(c, '\u{0592}' | '\u{0599}' | '\u{05A9}' | '\u{05AE}' | '\u{05A0}' | '\u{059A}' | '\u{05AD}')
}
fn is_letter(c: char) -> bool {
    ('\u{05D0}'..='\u{05EA}').contains(&c)
}
/// Characters with nothing to say: joiners, rafe, upper dot, nun hafukha.
fn is_ignorable(c: char) -> bool {
    matches!(c, '\u{034F}' | '\u{200C}' | '\u{200D}' | '\u{05BF}' | '\u{05C4}' | '\u{05C5}' | '\u{05C6}' | '\u{0323}')
}

/// Is this (pointed or not) word the divine name, possibly after one or two prefix letters?
/// Returns (prefix length in letters, read as Elohim).
fn divine_name(letters: &[Letter]) -> Option<(usize, bool)> {
    let cons: String = letters.iter().map(|l| l.base).collect();
    let pre = cons.strip_suffix("יהוה")?;
    let n = pre.chars().count();
    if n > 2 || !pre.chars().all(|c| "ובלכמהש".contains(c)) {
        return None;
    }
    let elohim = letters[n..].iter().any(|l| l.vowels.contains(&V::I));
    Some((n, elohim))
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum V {
    A,
    E,
    I,
    O,
    U,
    /// Qamats: "a", or "o" (qamats qatan) in a closed unstressed syllable.
    Qamats,
    Sheva,
    HatafA,
    HatafE,
    HatafO,
}

#[derive(Clone, Debug)]
struct Letter {
    base: char,
    dagesh: bool,
    sin: bool,
    meteg: bool,
    stress: bool,
    /// Holam written on a vav as a consonant (U+05BA): "vo", not "o".
    holam_haser: bool,
    vowels: Vec<V>,
}

impl Letter {
    fn full_vowel(&self) -> bool {
        self.vowels.iter().any(|v| !matches!(v, V::Sheva))
    }
    fn sheva(&self) -> bool {
        self.vowels == [V::Sheva]
    }
    fn none(&self) -> bool {
        self.vowels.is_empty()
    }
}

enum Token {
    /// `joined`: followed by a maqaf, so it has no stress of its own.
    Word { letters: Vec<Letter>, joined: bool, pause: bool },
    /// A pause: sof pasuq (long) or paseq.
    Pause(bool),
    Other,
}

fn split_words(text: &str) -> Vec<Token> {
    let mut out = Vec::new();
    let mut raw = String::new();
    let mut other = String::new();
    let flush_word = |raw: &mut String, out: &mut Vec<Token>, joined: bool| {
        if raw.is_empty() {
            return;
        }
        let letters = parse(raw);
        let pause = raw.contains(ETNAHTA);
        raw.clear();
        out.push(Token::Word { letters, joined, pause });
    };
    for c in text.chars() {
        let hebrew = ('\u{0591}'..='\u{05F4}').contains(&c) || is_ignorable(c);
        if hebrew && c != MAQAF && c != PASEQ && c != SOF_PASUQ {
            if !other.trim().is_empty() {
                out.push(Token::Other);
            }
            other.clear();
            raw.push(c);
            continue;
        }
        flush_word(&mut raw, &mut out, c == MAQAF);
        match c {
            MAQAF => {}
            SOF_PASUQ => out.push(Token::Pause(true)),
            PASEQ => out.push(Token::Pause(false)),
            c if c.is_whitespace() => {
                if !other.trim().is_empty() {
                    out.push(Token::Other);
                }
                other.clear();
            }
            c => other.push(c),
        }
    }
    flush_word(&mut raw, &mut out, false);
    if !other.trim().is_empty() {
        out.push(Token::Other);
    }
    out
}

fn parse(raw: &str) -> Vec<Letter> {
    let mut out: Vec<Letter> = Vec::new();
    for c in raw.chars() {
        if is_letter(c) {
            out.push(Letter { base: c, dagesh: false, sin: false, meteg: false, stress: false, holam_haser: false, vowels: vec![] });
            continue;
        }
        let Some(l) = out.last_mut() else { continue };
        match c {
            DAGESH => l.dagesh = true,
            SIN_DOT => l.sin = true,
            SHIN_DOT => {}
            METEG => l.meteg = true,
            '\u{05B0}' => l.vowels.push(V::Sheva),
            '\u{05B1}' => l.vowels.push(V::HatafE),
            '\u{05B2}' => l.vowels.push(V::HatafA),
            '\u{05B3}' => l.vowels.push(V::HatafO),
            '\u{05B4}' => l.vowels.push(V::I),
            '\u{05B5}' | '\u{05B6}' => l.vowels.push(V::E),
            '\u{05B7}' => l.vowels.push(V::A),
            '\u{05B8}' => l.vowels.push(V::Qamats),
            '\u{05B9}' => l.vowels.push(V::O),
            '\u{05BA}' => {
                l.vowels.push(V::O);
                l.holam_haser = true;
            }
            '\u{05BB}' => l.vowels.push(V::U),
            '\u{05C7}' => l.vowels.push(V::O),
            c if is_accent(c) && !is_pre_or_postpositive(c) => {
                // The last stress accent marks the stressed syllable (an earlier one, as in
                // ole veyored, falls before it).
                out.iter_mut().for_each(|l| l.stress = false);
                out.last_mut().unwrap().stress = true;
            }
            _ => {}
        }
    }
    out
}

const BGDKPT: &str = "בגדכךפףת";

/// Hebrew in our phoneme letters (`[[…]]`), the reading rules [`hebrew_piper`] uses; kept as
/// the readable form the rule tests check.
#[cfg(test)]
fn hebrew_phonemes(text: &str) -> String {
    let mut words: Vec<String> = Vec::new();
    for t in split_words(text) {
        match t {
            Token::Word { letters, joined, pause, .. } => {
                let mut w = match divine_name(&letters) {
                    Some((n, elohim)) => {
                        let mut p = word_phonemes(&letters[..n], true);
                        p.push_str(if elohim { "?eloh'im" } else { "?adon'aj" });
                        p
                    }
                    None => word_phonemes(&letters, joined),
                };
                if w.is_empty() {
                    continue;
                }
                if joined {
                    // Read together with the next word.
                    w.push('#');
                }
                words.push(w);
                if pause {
                    words.push("_:".into());
                }
            }
            Token::Pause(true) => words.push("_:".into()),
            Token::Pause(false) => words.push("_".into()),
            Token::Other => {} // not Hebrew: nothing eSpeak's Hebrew voice could say well
        }
    }
    let joined = words.join(" ").replace("# ", "");
    // Drop pauses that end the verse or repeat.
    let mut s = joined.trim_end_matches(|c| c == ' ' || c == '_' || c == ':').to_string();
    while s.contains("_: _:") {
        s = s.replace("_: _:", "_:");
    }
    if s.is_empty() {
        return String::new();
    }
    format!("[[{s}]]")
}

/// One word's phonemes. `unstressed`: a proclitic word (before a maqaf) with no stress mark.
fn word_phonemes(l: &[Letter], unstressed: bool) -> String {
    let n = l.len();
    // Which letters' vowels a vav or yod stands for, and which are silent.
    let mut silent = vec![false; n];
    let mut vowel_of: Vec<Vec<V>> = l.iter().map(|x| x.vowels.clone()).collect();
    for i in 0..n {
        let prev_none = i == 0 || l[i - 1].none();
        match l[i].base {
            // Shuruq (וּ) and holam male (וֹ): a vowel, not a consonant.
            'ו' if l[i].dagesh && l[i].none() && prev_none => {
                silent[i] = true;
                vowel_of[i] = vec![V::U];
            }
            'ו' if l[i].vowels == [V::O] && !l[i].holam_haser && (i == 0 || prev_none) => {
                silent[i] = true;
            }
            // The WLC usually writes holam male with the dot on the letter before the vav.
            'ו' if l[i].none() && !l[i].dagesh && i > 0 && l[i - 1].vowels == [V::O] => silent[i] = true,
            // Vowel letters: yod after i/e, yod in final ָיו, final he, quiescent aleph and ayin.
            'י' if l[i].none() && !l[i].dagesh && i > 0 => {
                let p = &l[i - 1].vowels;
                let av = p == &[V::Qamats] && i + 2 == n && l[i + 1].base == 'ו' && l[i + 1].none();
                if p.contains(&V::I) || p.contains(&V::E) || av {
                    silent[i] = true;
                }
            }
            'ה' if i + 1 == n && l[i].none() && !l[i].dagesh => silent[i] = true,
            'א' if !l[i].full_vowel() => silent[i] = true,
            'ע' if !l[i].full_vowel() && !(i + 1 == n && l[i].vowels == [V::A]) => silent[i] = true,
            _ => {}
        }
    }
    let forte = |i: usize| l[i].dagesh && i > 0 && l[i - 1].full_vowel() && !matches!(l[i].base, 'ו' | 'ה');
    // Sheva: vocal at the start of a word, after another sheva, under a doubled letter, after a
    // meteg, or between two identical letters; otherwise silent.
    let mut vocal = vec![false; n];
    for i in 0..n {
        if !l[i].sheva() || i + 1 == n {
            continue;
        }
        let prev_sheva = i > 0 && l[i - 1].sheva() && !vocal[i - 1];
        let same_next = i + 1 < n && l[i + 1].base == l[i].base;
        vocal[i] = i == 0 || (i == 1 && silent[0]) || prev_sheva || forte(i) || (i > 0 && l[i - 1].meteg) || same_next;
    }
    // The stressed letter: from the accent, else the last full vowel (unless proclitic).
    let stress_at = if unstressed {
        None
    } else {
        // A verse's last word has no accent: its silluq (the same mark as meteg) shows the stress.
        l.iter().position(|x| x.stress).or_else(|| l.iter().rposition(|x| x.meteg)).or_else(|| (0..n).rev().find(|&i| vowel_of[i].iter().any(|v| !matches!(v, V::Sheva))))
    };
    let mut out = String::new();
    let mut stressed = false;
    let mut stress_here = |out: &mut String, i: usize| {
        if !stressed && stress_at.is_some_and(|s| i >= s) {
            out.push('\'');
            stressed = true;
        }
    };
    for i in 0..n {
        let x = &l[i];
        let last = i + 1 == n;
        // Furtive patah: under a final ח, ע or הּ it's said before the consonant.
        let furtive = last && x.vowels == [V::A] && (matches!(x.base, 'ח' | 'ע') || (x.base == 'ה' && x.dagesh));
        if furtive {
            out.push('a');
        }
        if !silent[i] {
            out.push_str(consonant(x));
        }
        if furtive {
            continue;
        }
        for v in vowel_of[i].clone() {
            let s = match v {
                V::Sheva if vocal[i] => "e",
                V::Sheva => "",
                V::A | V::HatafA => "a",
                V::E | V::HatafE => "e",
                V::I => "i",
                V::O | V::HatafO => "o",
                V::U => "u",
                V::Qamats => {
                    // Qamats qatan: closed (next letter has a silent sheva, or ends the word with
                    // no vowel), unstressed, and no meteg.
                    let closed = i + 1 < n
                        && ((l[i + 1].sheva() && !vocal[i + 1]) || (i + 2 == n && l[i + 1].none() && !silent[i + 1]));
                    let stressed_here = stress_at == Some(i);
                    if closed && !stressed_here && !x.meteg { "o" } else { "a" }
                }
            };
            if s.is_empty() {
                continue;
            }
            if !matches!(v, V::Sheva | V::HatafA | V::HatafE | V::HatafO) {
                stress_here(&mut out, i);
            }
            out.push_str(s);
        }
    }
    out
}

/// A stretch of a Hebrew verse for the Piper voice, up to a pause: its IPA (in the symbols the
/// voice was trained on), its words as (weight, word number in the verse), and the pause after it
/// in seconds.
#[derive(Clone, Debug, PartialEq)]
pub struct HebrewPiece {
    pub ipa: String,
    pub words: Vec<(u32, u32)>,
    pub pause: f32,
}

/// A pointed Hebrew verse for the Piper voice, split at its pauses (etnachta, paseq; sof pasuq
/// ends it). Same reading rules as [`hebrew_phonemes`]; word numbers count whitespace-separated
/// pieces with a letter, as the page does.
pub fn hebrew_piper(text: &str) -> Vec<HebrewPiece> {
    let mut pieces = Vec::new();
    let mut cur = HebrewPiece { ipa: String::new(), words: Vec::new(), pause: 0.0 };
    let flush = |cur: &mut HebrewPiece, pieces: &mut Vec<HebrewPiece>, pause: f32| {
        let ipa = cur.ipa.trim().to_string();
        if !ipa.is_empty() {
            pieces.push(HebrewPiece { ipa, words: std::mem::take(&mut cur.words), pause });
        }
        cur.ipa.clear();
        cur.words.clear();
    };
    let mut number = 0u32;
    for token in text.split_whitespace() {
        let counted = token.chars().any(char::is_alphanumeric);
        let mut said = String::new();
        let mut after: Option<f32> = None;
        for t in split_words(token) {
            match t {
                Token::Word { letters, joined, pause, .. } => {
                    let w = match divine_name(&letters) {
                        Some((n, elohim)) => {
                            let mut p = word_phonemes(&letters[..n], true);
                            p.push_str(if elohim { "?eloh'im" } else { "?adon'aj" });
                            p
                        }
                        None => word_phonemes(&letters, joined),
                    };
                    said.push_str(&piper_ipa(&w, said.is_empty()));
                    if pause {
                        after = Some(0.35);
                    }
                }
                Token::Pause(true) => after = Some(after.unwrap_or(0.0).max(0.0)),
                Token::Pause(false) => after = Some(after.unwrap_or(0.15).max(0.15)),
                Token::Other => {}
            }
        }
        if !said.is_empty() {
            if !cur.ipa.is_empty() {
                cur.ipa.push(' ');
            }
            cur.ipa.push_str(&said);
        }
        if counted {
            if !said.is_empty() {
                cur.words.push((said.chars().count() as u32 + 2, number));
            }
            number += 1;
        }
        if let Some(p) = after {
            flush(&mut cur, &mut pieces, p);
        }
    }
    flush(&mut cur, &mut pieces, 0.0);
    pieces
}

/// Our phoneme letters → the IPA the Piper Hebrew voice knows. A word-initial glottal stop is
/// dropped (the voice's training text never has one); the stress mark already sits before the
/// stressed vowel, as the voice expects.
fn piper_ipa(phonemes: &str, word_start: bool) -> String {
    let mut out = String::with_capacity(phonemes.len() + 4);
    for (i, c) in phonemes.chars().enumerate() {
        match c {
            '?' if i == 0 && word_start => {}
            '?' => out.push('ʔ'),
            'X' => out.push('χ'),
            'R' => out.push('ʁ'),
            'S' => out.push('ʃ'),
            '\'' => out.push('ˈ'),
            c => out.push(c),
        }
    }
    out
}

fn consonant(x: &Letter) -> &'static str {
    let hard = x.dagesh && BGDKPT.contains(x.base);
    match x.base {
        'א' | 'ע' => "?",
        'ב' => if hard { "b" } else { "v" },
        'ג' => "g",
        'ד' => "d",
        'ה' => "h",
        'ו' => "v",
        'ז' => "z",
        'ח' => "X",
        'ט' | 'ת' => "t",
        'י' => "j",
        'כ' | 'ך' => if hard { "k" } else { "X" },
        'ל' => "l",
        'מ' | 'ם' => "m",
        'נ' | 'ן' => "n",
        'ס' => "s",
        'פ' | 'ף' => if hard { "p" } else { "f" },
        'צ' | 'ץ' => "ts",
        'ק' => "k",
        'ר' => "R",
        'ש' => if x.sin { "s" } else { "S" },
        _ => "",
    }
}

// ---------- Greek ----------

/// Polytonic Greek in the monotonic spelling modern Greek voices expect: breathings and iota
/// subscripts dropped, every accent written as the tonos.
pub fn greek_monotonic(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.nfd() {
        match c {
            // Smooth/rough breathing, koronis, iota subscript: not written.
            '\u{0313}' | '\u{0314}' | '\u{0343}' | '\u{0345}' => {}
            // Grave and circumflex become the acute (tonos).
            '\u{0300}' | '\u{0342}' | '\u{0301}' => {
                if !out.ends_with('\u{0301}') {
                    out.push('\u{0301}');
                }
            }
            c => out.push(c),
        }
    }
    out.nfc().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ph(s: &str) -> String {
        hebrew_phonemes(s)
    }

    #[test]
    fn genesis_1_1() {
        let v = "בְּרֵאשִׁ֖ית בָּרָ֣א אֱלֹהִ֑ים אֵ֥ת הַשָּׁמַ֖יִם וְאֵ֥ת הָאָֽרֶץ׃";
        assert_eq!(ph(v), "[[beReS'it baR'a ?eloh'im _: ?'et haSam'ajim ve?'et ha?'aRets]]");
    }

    #[test]
    fn hebrew_for_piper() {
        // Psalm 23:1 (WLC): words numbered as the page numbers them; the divine name as Adonai.
        let v = "מִזְמֹ֥ור לְדָוִ֑ד יְהוָ֥ה רֹ֝עִ֗י לֹ֣א אֶחְסָֽר׃";
        let p = hebrew_piper(v);
        assert_eq!(p.len(), 2, "{p:?}");
        assert_eq!(p[0].ipa, "mizmˈoʁ ledavˈid");
        assert_eq!(p[0].pause, 0.35);
        assert_eq!(p[0].words.iter().map(|w| w.1).collect::<Vec<_>>(), [0, 1]);
        assert!(p[1].ipa.starts_with("adonˈaj ʁoʔˈi lˈo"), "{}", p[1].ipa);
        assert_eq!(p[1].words.iter().map(|w| w.1).collect::<Vec<_>>(), [2, 3, 4, 5]);
        // Maqaf: one word on the page, said together; paseq: a short pause.
        let q = hebrew_piper("עַֽל־מֵ֖י ׀ מְנֻח֣וֹת");
        assert_eq!(q.len(), 2, "{q:?}");
        assert_eq!(q[0].words.len(), 1);
        assert_eq!(q[0].pause, 0.15);
        assert_eq!(q[1].words, vec![(q[1].ipa.chars().count() as u32 + 2, 1)]); // ׀ is not a word
    }

    #[test]
    fn divine_name_and_vowel_letters() {
        // Deuteronomy 6:4
        let v = "שְׁמַ֖ע יִשְׂרָאֵ֑ל יְהוָ֥ה אֱלֹהֵ֖ינוּ יְהוָ֥ה ׀ אֶחָֽד׃";
        assert_eq!(ph(v), "[[Sem'a jisRa?'el _: ?adon'aj ?eloh'enu ?adon'aj _ ?eX'ad]]");
        // Prefixed, and pointed as Elohim after Adonai.
        assert_eq!(ph("לַֽיהוָ֔ה"), "[[la?adon'aj]]");
        assert_eq!(ph("אֲדֹנָ֥י יְהוִ֖ה"), "[[?adon'aj ?eloh'im]]");
        // Psalm 23:1: holam male, final he silent.
        assert_eq!(ph("יְהוָ֥ה רֹ֝עִ֗י לֹ֣א אֶחְסָֽר׃"), "[[?adon'aj Ro?'i l'o ?eXs'aR]]");
    }

    #[test]
    fn qamats_qatan_furtive_patah_maqaf() {
        // כָּל־ (kol) before a maqaf, joined to the next word; ר֫וּחַ (ruach); חָכְמָה (chochmah).
        assert_eq!(ph("כָּל־הָאָ֖רֶץ"), "[[kolha?'aRets]]");
        assert_eq!(ph("ר֣וּחַ"), "[[R'uaX]]");
        assert_eq!(ph("חָכְמָ֥ה"), "[[XoXm'a]]");
        assert_eq!(ph("וּמֶ֥לֶךְ"), "[[um'eleX]]");
        // Holam male with the dot before the vav (as the WLC writes it): tehom, not tehovm.
        assert_eq!(ph("תְה֑וֹם"), "[[teh'om]]");
        assert_eq!(ph("תְהֹ֑ום"), "[[teh'om]]");
        // Nothing Hebrew to read.
        assert_eq!(ph("123"), "");
    }

    #[test]
    fn greek() {
        assert_eq!(greek_monotonic("Ἐν ἀρχῇ ἦν ὁ λόγος, καὶ θεὸς"), "Εν αρχή ήν ο λόγος, καί θεός");
    }
}

/// Reads the whole WLC (`BSR_WLC=../../../data/wlc.json cargo test … wlc_sample -- --ignored --nocapture`)
/// and prints a sample, to listen for and check by eye.
#[cfg(test)]
#[test]
#[ignore]
fn wlc_sample() {
    let path = std::env::var("BSR_WLC").unwrap();
    let d: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let mut n = 0;
    for b in d["content"]["books"].as_array().unwrap() {
        for (ci, ch) in b["chapters"].as_array().unwrap().iter().enumerate() {
            for (vi, v) in ch.as_array().unwrap().iter().enumerate() {
                let p = hebrew_phonemes(v.as_str().unwrap());
                assert!(p.starts_with("[[") && !p[2..].contains("[[") && !p[2..p.len() - 2].contains("]]"));
                n += 1;
                let id = b["id"].as_str().unwrap();
                if (id, ci) == ("PSA", 22) || (id == "GEN" && ci == 0 && vi < 3) || (id, ci, vi) == ("DEU", 5, 3) || (id, ci, vi) == ("ISA", 52, 4) {
                    println!("{} {}:{} {p}", b["id"], ci + 1, vi + 1);
                }
            }
        }
    }
    println!("{n} verses");
}

/// Prints `hebrew_phonemes` of $BSR_HE (for making listening samples).
#[cfg(test)]
#[test]
#[ignore]
fn print_phonemes() {
    println!("PH {}", hebrew_phonemes(&std::env::var("BSR_HE").unwrap()));
}
