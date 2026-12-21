//! Verse text → the pieces the voices speak, shared by the app (bsr-app's voices.rs) and the
//! website's reader (bsr-webvoice), so both pronounce and time words the same way.
//!
//! A verse is spoken piece by piece (a sentence, or for Hebrew up to a pause). Each piece has
//! what to say (text for Kokoro, phonemes for Piper), its words as (weight, word number), and the
//! pause after it. Word numbers count the verse's whitespace-separated words that have a letter or
//! digit, as the page does.

mod text;
pub use text::{greek_monotonic, hebrew_piper, HebrewPiece};

/// A short breath between pieces (the models leave almost none).
pub const SENTENCE_PAUSE: f32 = 0.25;

/// A piece of a verse to speak: text (Kokoro) or phonemes (Piper), its words as (weight, word
/// number), and the pause after it.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub say: String,
    pub words: Vec<(u32, u32)>,
    pub pause: f32,
}

/// When each word starts, in ms, in a piece `ms` long: [(ms, word number)]. Words get time in
/// proportion to their weight (`words`: (weight, word number)).
pub fn word_times(ms: u32, words: &[(u32, u32)]) -> Vec<(u32, u32)> {
    let total: u32 = words.iter().map(|w| w.0).sum::<u32>().max(1);
    let mut acc = 0;
    words
        .iter()
        .map(|&(weight, n)| {
            let t = (ms as u64 * acc as u64 / total as u64) as u32;
            acc += weight;
            (t, n)
        })
        .collect()
}

/// The verse's whitespace-separated words that the page numbers (those with a letter or digit):
/// (byte start, byte end, weight, word number).
pub fn numbered_words(text: &str) -> Vec<(usize, usize, u32, u32)> {
    let mut words = Vec::new();
    let mut n = 0u32;
    let mut at = 0;
    for token in text.split_whitespace() {
        let start = at + text[at..].find(token).unwrap_or(0);
        at = start + token.len();
        if token.chars().any(char::is_alphanumeric) {
            let weight = token.chars().filter(|c| c.is_alphanumeric()).count() as u32 + 2;
            words.push((start, start + token.len(), weight, n));
            n += 1;
        }
    }
    words
}

/// English: sentence by sentence (Kokoro's own splitting), each with its words.
pub fn english_pieces(text: &str) -> Vec<Piece> {
    let words = numbered_words(text);
    let mut out = Vec::new();
    let mut cursor = 0;
    for s in bsr_kokoro::sentences(text) {
        let start = text[cursor..].find(s.as_str()).map_or(cursor, |i| cursor + i);
        let end = start + s.len();
        cursor = end;
        let mine = words.iter().filter(|w| w.0 < end && w.1 > start).map(|w| (w.2, w.3)).collect();
        out.push(Piece { say: s, words: mine, pause: SENTENCE_PAUSE });
    }
    out
}

/// [`english_pieces`], but a long first sentence is split at its first comma, semicolon or colon,
/// so speech can start sooner when nothing has been made ahead.
pub fn english_pieces_quick_start(text: &str) -> Vec<Piece> {
    let mut out = english_pieces(text);
    let Some(first) = out.first() else { return out };
    if first.say.len() < 60 {
        return out;
    }
    let s = first.say.clone();
    let Some(cut) = s.char_indices().find(|&(i, c)| matches!(c, ',' | ';' | ':') && i >= 20 && s.len() - i > 25).map(|(i, _)| i + 1) else {
        return out;
    };
    // Word numbers by position in the verse: the sentence starts where it's found.
    let words = numbered_words(text);
    let start = text.find(s.as_str()).unwrap_or(0);
    let part = |a: usize, b: usize| words.iter().filter(|w| w.0 < start + b && w.1 > start + a).map(|w| (w.2, w.3)).collect();
    let (head, tail) = (s[..cut].to_string(), s[cut..].trim_start().to_string());
    let tail_at = s.len() - tail.len();
    let rest = out.remove(0);
    out.insert(0, Piece { say: tail, words: part(tail_at, s.len()), pause: rest.pause });
    out.insert(0, Piece { say: head, words: part(0, cut), pause: 0.1 });
    out
}

/// Mandarin for the Kokoro voices: sentence by sentence, as phonemes (Kokoro's own Chinese
/// pronunciation, bsr_kokoro::zh). Chinese punctuation becomes the ASCII mark the voices know, so
/// commas and full stops still give their pauses (Kokoro's symbol list has no full-width marks).
/// A sentence too long for one call is split between clauses.
pub fn mandarin_pieces(text: &str, zh: &bsr_kokoro::zh::Zh) -> Vec<Piece> {
    // Room left under the model's limit for the end marks the model adds.
    const BUDGET: usize = bsr_kokoro::MAX_TOKENS - 20;
    let words = numbered_words(text);
    let say = |s: &str| -> String {
        zh.phonemes(s)
            .chars()
            .map(|c| match c {
                '，' | '、' => ',',
                '。' => '.',
                '！' => '!',
                '？' => '?',
                '；' => ';',
                '：' => ':',
                '—' | '–' => '—',
                c => c,
            })
            .filter(|c| !matches!(c, '“' | '”' | '‘' | '’' | '「' | '」' | '『' | '』' | '《' | '》' | '（' | '）' | '(' | ')'))
            .collect::<String>()
            .trim()
            .to_string()
    };
    // Sentence ends, then clause ends inside a sentence that is too long.
    let cut = |s: &str, marks: &[char]| -> Vec<(usize, usize)> {
        let mut out = Vec::new();
        let mut start = 0;
        for (i, c) in s.char_indices() {
            if marks.contains(&c) {
                let end = i + c.len_utf8();
                out.push((start, end));
                start = end;
            }
        }
        if start < s.len() {
            out.push((start, s.len()));
        }
        out
    };
    let mut spans = Vec::new();
    for (a, b) in cut(text, &['。', '！', '？', '；', '.', '!', '?', ';']) {
        if bsr_kokoro::tokenize(&say(&text[a..b])).len() <= BUDGET {
            spans.push((a, b));
            continue;
        }
        // Join clauses while they fit.
        let mut cur: Option<(usize, usize)> = None;
        for (x, y) in cut(&text[a..b], &['，', '、', '：', ',', ':']) {
            let (x, y) = (a + x, a + y);
            cur = match cur {
                Some((s, _)) if bsr_kokoro::tokenize(&say(&text[s..y])).len() <= BUDGET => Some((s, y)),
                Some(c) => {
                    spans.push(c);
                    Some((x, y))
                }
                None => Some((x, y)),
            };
        }
        spans.extend(cur);
    }
    let mut out: Vec<Piece> = Vec::new();
    for (start, end) in spans {
        let mine: Vec<(u32, u32)> = words.iter().filter(|w| w.0 < end && w.1 > start).map(|w| (w.2, w.3)).collect();
        let s = say(&text[start..end]);
        if s.chars().any(char::is_alphabetic) {
            out.push(Piece { say: s, words: mine, pause: SENTENCE_PAUSE });
        } else if let Some(last) = out.last_mut() {
            for w in mine {
                if !last.words.contains(&w) {
                    last.words.push(w);
                }
            }
        }
    }
    // A word shared by two pieces (Chinese has no spaces, so a verse is often one "word") is
    // timed once, in the first piece.
    let mut seen = std::collections::HashSet::new();
    for p in &mut out {
        p.words.retain(|w| seen.insert(w.1));
    }
    out
}

/// Hebrew: up to each pause, as phonemes for the Piper voice.
pub fn hebrew_pieces(text: &str) -> Vec<Piece> {
    hebrew_piper(text).into_iter().map(|p| Piece { say: p.ipa, words: p.words, pause: p.pause.max(0.1) }).collect()
}

/// Greek for the Piper voice: monotonic spelling, without what eSpeak would spell out letter by
/// letter (the elision mark in δι’, an accent on a one-letter word such as ὃ).
pub fn greek_for_piper(text: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    let mono = greek_monotonic(text).replace(['\u{02BC}', '\u{2019}', '\''], "");
    mono.split(' ')
        .map(|w| {
            if w.chars().filter(|c| c.is_alphabetic()).count() == 1 {
                w.nfd().filter(|&c| c != '\u{0301}').nfc().collect::<String>()
            } else {
                w.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Greek: sentence by sentence (at . ; !), as phonemes for the Piper voice.
pub fn greek_pieces(text: &str) -> Result<Vec<Piece>, String> {
    let words = numbered_words(text);
    let mut out = Vec::new();
    let mut start = 0;
    let ends: Vec<usize> = text
        .char_indices()
        .filter(|&(_, c)| matches!(c, '.' | ';' | '\u{037E}' | '!'))
        .map(|(i, c)| i + c.len_utf8())
        .chain([text.len()])
        .collect();
    for end in ends {
        if end <= start {
            continue;
        }
        let piece = &text[start..end];
        let phonemes = bsr_kokoro::piper::greek_sentences(&greek_for_piper(piece)).map_err(|e| e.to_string())?.join(" ");
        let mine: Vec<(u32, u32)> = words.iter().filter(|w| w.0 < end && w.1 > start).map(|w| (w.2, w.3)).collect();
        if !phonemes.trim().is_empty() {
            out.push(Piece { say: phonemes, words: mine, pause: SENTENCE_PAUSE });
        } else if let Some(last) = out.last_mut() {
            last.words.extend(mine);
        }
        start = end;
    }
    Ok(out)
}


/// The Piper voices' languages besides Hebrew and Greek, by the app's language code: the eSpeak
/// language used to pronounce them.
pub fn piper_espeak_lang(lang: &str) -> Option<&'static str> {
    match lang {
        // The fast English voice pack (0.3.19): an American voice.
        "en" => Some("en-us"),
        "ar" => Some("ar"),
        "fa" => Some("fa"),
        "fr" => Some("fr"),
        "ko" => Some("ko"),
        // The international voices added in 0.3.14 (one per language; eSpeak's matching variant).
        "es" => Some("es-419"), // the voice is Mexican Spanish
        "pt" => Some("pt-br"),  // the voice is Brazilian Portuguese
        "ru" => Some("ru"), "uk" => Some("uk"), "cs" => Some("cs"), "de" => Some("de"), "pl" => Some("pl"),
        "sk" => Some("sk"), "vi" => Some("vi"), "it" => Some("it"), "bn" => Some("bn"), "ta" => Some("ta"),
        "gu" => Some("gu"), "kn" => Some("kn"), "mr" => Some("mr"), "te" => Some("te"), "ur" => Some("ur"),
        "nl" => Some("nl"), "ne" => Some("ne"), "hu" => Some("hu"), "da" => Some("da"), "sr" => Some("sr"),
        "hi" => Some("hi"), "tr" => Some("tr"), "sw" => Some("sw"),
        _ => None,
    }
}

/// What eSpeak reads better: typographic apostrophes as plain ones (French qu’il, l’Éternel), and
/// for Arabic, [`arabic_for_espeak`]. Only what the voice is given; the text shown is unchanged.
fn for_espeak(text: &str, lang: &str) -> String {
    let t = text.replace(['\u{2019}', '\u{02BC}'], "'");
    if lang == "ar" { arabic_for_espeak(&t) } else { t }
}

const SHADDA: char = '\u{0651}';
/// The short-vowel marks (fathatan … sukun, without shadda).
fn is_haraka(c: char) -> bool {
    matches!(c, '\u{064B}'..='\u{0650}' | '\u{0652}')
}
/// The "sun letters", into which the l of al- blends (as-samaawaat, ar-rabb).
fn is_sun_letter(c: char) -> bool {
    "تثدذرزسشصضطظلن".contains(c)
}

/// Fully vowel-marked Arabic (the Van Dyck) as eSpeak reads it correctly:
///  - shadda before the vowel mark: Unicode order puts the vowel first, and eSpeak then drops the
///    vowel after a doubled letter (رَبَّ read "rabb" instead of "rabba");
///  - the name of God, ٱللهُ (written without shadda and dagger alef), as ٱلّٰهُ: "allaahu";
///  - the l of al- dropped before a doubled sun letter (ٱلسَّمَاوَاتِ "as-samaawaati").
pub fn arabic_for_espeak(text: &str) -> String {
    // 1. Shadda first.
    let chars: Vec<char> = text.chars().collect();
    let mut a: Vec<char> = Vec::with_capacity(chars.len());
    let mut i = 0;
    while i < chars.len() {
        let mut j = i;
        while j < chars.len() && is_haraka(chars[j]) {
            j += 1;
        }
        if j > i && chars.get(j) == Some(&SHADDA) {
            a.push(SHADDA);
            a.extend(&chars[i..j]);
            i = j + 1;
        } else {
            a.push(chars[i]);
            i += 1;
        }
    }
    // 2. The name of God: ٱلله / الله, then at most one vowel mark, then the end of the word.
    let mut b: Vec<char> = Vec::with_capacity(a.len());
    let mut i = 0;
    while i < a.len() {
        let starts = matches!(a[i], '\u{0671}' | '\u{0627}') && a.get(i + 1) == Some(&'ل') && a.get(i + 2) == Some(&'ل') && a.get(i + 3) == Some(&'ه');
        let mut end = i + 4;
        if starts && a.get(end).is_some_and(|&c| is_haraka(c)) {
            end += 1;
        }
        let word_end = a.get(end).is_none_or(|c| !c.is_alphabetic() && !is_haraka(*c) && *c != SHADDA);
        if starts && word_end {
            b.extend(['\u{0671}', 'ل', SHADDA, '\u{0670}', 'ه']);
            b.extend(&a[i + 4..end]);
            i = end;
        } else {
            b.push(a[i]);
            i += 1;
        }
    }
    // 3. ٱل + sun letter + shadda: the l is silent.
    let mut out = String::with_capacity(b.len() * 2);
    for (k, &c) in b.iter().enumerate() {
        let silent_l = c == 'ل'
            && k > 0
            && b[k - 1] == '\u{0671}'
            && b.get(k + 1).is_some_and(|&n| is_sun_letter(n))
            && b.get(k + 2) == Some(&SHADDA)
            && !(b.get(k + 1) == Some(&'ل') && b.get(k + 3) == Some(&'\u{0670}')); // not the name of God
        if !silent_l {
            out.push(c);
        }
    }
    out
}

/// Arabic, Persian, French, Korean…: sentence by sentence (at . ? ! and ؟), as phonemes for the
/// language's Piper voice. Words keep their numbers, for the word-by-word highlight.
pub fn espeak_pieces(text: &str, lang: &str) -> Result<Vec<Piece>, String> {
    let espeak = piper_espeak_lang(lang).ok_or_else(|| format!("no voice for {lang}"))?;
    let words = numbered_words(text);
    let mut out = Vec::new();
    let mut start = 0;
    let ends: Vec<usize> = text
        .char_indices()
        .filter(|&(_, c)| matches!(c, '.' | '?' | '!' | '\u{061F}'))
        .map(|(i, c)| i + c.len_utf8())
        .chain([text.len()])
        .collect();
    for end in ends {
        if end <= start {
            continue;
        }
        let piece = &text[start..end];
        let phonemes = bsr_kokoro::piper::espeak_sentences(&for_espeak(piece, lang), espeak).map_err(|e| e.to_string())?.join(" ");
        let mine: Vec<(u32, u32)> = words.iter().filter(|w| w.0 < end && w.1 > start).map(|w| (w.2, w.3)).collect();
        if !phonemes.trim().is_empty() {
            out.push(Piece { say: phonemes, words: mine, pause: SENTENCE_PAUSE });
        } else if let Some(last) = out.last_mut() {
            last.words.extend(mine);
        }
        start = end;
    }
    Ok(out)
}

#[cfg(test)]
mod arabic_tests {
    use super::arabic_for_espeak as f;

    #[test]
    fn shadda_goes_before_the_vowel() {
        // رَبَّ written ر + fatha + ب + fatha + shadda (Unicode order) -> shadda first.
        assert_eq!(f("\u{0631}\u{064E}\u{0628}\u{064E}\u{0651}"), "\u{0631}\u{064E}\u{0628}\u{0651}\u{064E}");
    }

    #[test]
    fn the_name_of_god() {
        assert_eq!(f("ٱللهُ"), "ٱلّٰهُ");
        assert_eq!(f("بِٱللهِ"), "بِٱلّٰهِ");
        assert_eq!(f("ٱللهُ."), "ٱلّٰهُ.");
        // Not other words starting the same way: al-lahab (flame) has its own vowels.
        let lahab = "ٱلل\u{064E}\u{0651}هَبِ";
        assert!(!f(lahab).contains('\u{0670}'), "{}", f(lahab));
    }

    #[test]
    fn the_l_of_al_is_silent_before_sun_letters() {
        // (Expected forms written with the shadda first, as the function puts it.)
        assert_eq!(f("ٱلسَّمَاوَاتِ"), "\u{0671}\u{0633}\u{0651}\u{064E}\u{0645}\u{064E}\u{0627}\u{0648}\u{064E}\u{0627}\u{062A}\u{0650}");
        assert_eq!(f("ٱلرَّبُّ"), "\u{0671}\u{0631}\u{0651}\u{064E}\u{0628}\u{0651}\u{064F}");
        // Moon letters keep it.
        assert_eq!(f("ٱلْعَالَمَ"), "ٱلْعَالَمَ");
    }
}

#[cfg(test)]
mod quick_start_tests {
    use super::*;

    #[test]
    fn a_long_first_sentence_starts_with_its_first_clause() {
        let v = "In the beginning was the Word, and the Word was with God, and the Word was God. The same was in the beginning with God.";
        let p = english_pieces_quick_start(v);
        assert_eq!(p.iter().map(|p| p.say.as_str()).collect::<Vec<_>>(), ["In the beginning was the Word,", "and the Word was with God, and the Word was God.", "The same was in the beginning with God."]);
        let nums = |p: &Piece| p.words.iter().map(|w| w.1).collect::<Vec<_>>();
        assert_eq!(nums(&p[0]), [0, 1, 2, 3, 4, 5]);
        assert_eq!(nums(&p[1]), (6..17).collect::<Vec<_>>());
        assert_eq!(english_pieces_quick_start("Jesus wept."), english_pieces("Jesus wept."));
    }
}
