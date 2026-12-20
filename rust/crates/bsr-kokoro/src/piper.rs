//! Piper (VITS) voices: a voice is an `.onnx` model plus its `.onnx.json` config, which maps
//! phonemes (single code points) to model ids. Greek takes eSpeak's IPA, the way Piper's own
//! phonemizer does; Hebrew takes IPA made by the app from the pointed text.

use std::collections::HashMap;
#[cfg(feature = "onnx")]
use std::path::Path;
#[cfg(feature = "onnx")]
use std::sync::Mutex;

use unicode_normalization::UnicodeNormalization;

use crate::Error;

const PAD: &str = "_";
const BOS: &str = "^";
const EOS: &str = "$";

/// A voice's config: sample rate, phoneme ids and default pace.
#[derive(Clone, Debug)]
pub struct Config {
    pub sample_rate: u32,
    pub noise_scale: f32,
    pub length_scale: f32,
    pub noise_w: f32,
    /// Voices trained on several speakers (e.g. the Google Indic voices) take a speaker number.
    pub num_speakers: u32,
    /// Which speaker to use, for a multi-speaker voice (from the app's voice list).
    pub speaker: i64,
    ids: HashMap<char, Vec<i64>>,
}

impl Config {
    pub fn parse(json: &[u8]) -> Result<Self, Error> {
        let bad = |m: &str| Error::Format(format!("Piper voice config: {m}"));
        let v: serde_json::Value = serde_json::from_slice(json).map_err(|e| bad(&e.to_string()))?;
        let mut ids = HashMap::new();
        for (k, list) in v["phoneme_id_map"].as_object().ok_or_else(|| bad("no phoneme ids"))? {
            let mut chars = k.chars();
            let (Some(c), None) = (chars.next(), chars.next()) else { continue };
            let list: Vec<i64> = list.as_array().into_iter().flatten().filter_map(|x| x.as_i64()).collect();
            ids.insert(c, list);
        }
        for need in [PAD, BOS, EOS] {
            if !ids.contains_key(&need.chars().next().unwrap()) {
                return Err(bad("no pad/start/end ids"));
            }
        }
        let num = |k: &str, d: f64| v["inference"][k].as_f64().unwrap_or(d) as f32;
        let sample_rate = v["audio"]["sample_rate"].as_u64().filter(|&r| (8000..=48000).contains(&r)).ok_or_else(|| bad("sample rate"))? as u32;
        let num_speakers = v["num_speakers"].as_u64().unwrap_or(1).max(1) as u32;
        Ok(Config { sample_rate, noise_scale: num("noise_scale", 0.667), length_scale: num("length_scale", 1.0), noise_w: num("noise_w", 0.8), num_speakers, speaker: 0, ids })
    }

    /// Phonemes → ids as Piper makes them: start, then each phoneme (decomposed into code
    /// points) followed by a pad, then end. Unknown phonemes are skipped.
    pub fn ids(&self, phonemes: &str) -> Vec<i64> {
        let id = |c: char| self.ids.get(&c).cloned().unwrap_or_default();
        let pad = id('_');
        let mut out = id('^');
        out.extend(&pad);
        for c in phonemes.nfd() {
            if let Some(i) = self.ids.get(&c) {
                out.extend(i);
                out.extend(&pad);
            }
        }
        out.extend(id('$'));
        out
    }
}

/// Greek text → Piper's phonemes, sentence by sentence (see [`espeak_sentences`]).
pub fn greek_sentences(text: &str) -> Result<Vec<String>, Error> {
    espeak_sentences(text, "el")
}

/// Text → Piper's phonemes for the eSpeak language `lang` ("el", "ar", "fa", "fr", …), sentence by
/// sentence: eSpeak IPA per clause, each followed by its punctuation (and a space after , ; :), as
/// Piper's own phonemizer does. Arabic-script punctuation (، ؛ ؟) counts as , ; ?.
pub fn espeak_sentences(text: &str, lang: &str) -> Result<Vec<String>, Error> {
    let mut sentences = Vec::new();
    let mut current = String::new();
    let mut clause = String::new();
    let flush = |clause: &mut String, term: Option<char>, current: &mut String, sentences: &mut Vec<String>| -> Result<(), Error> {
        let words = clause.trim();
        if !words.is_empty() {
            let ph = bsr_espeak::text_to_ipa_plain(words, lang).map_err(|e| Error::Espeak(e.to_string()))?;
            let ph = strip_flags(ph.trim());
            current.push_str(&if lang == "el" { palatal_i(&ph) } else { ph });
        }
        clause.clear();
        match term {
            Some(t @ (',' | ':' | ';')) => {
                current.push(t);
                current.push(' ');
            }
            Some(t) => {
                current.push(t);
                let s = std::mem::take(current);
                if !s.trim().is_empty() {
                    sentences.push(s.trim().to_string());
                }
            }
            None => {}
        }
        Ok(())
    };
    let chars: Vec<char> = text.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        // eSpeak doesn't end a sentence at a period followed by a lowercase word.
        let lower_next = || chars[i + 1..].iter().find(|c| !c.is_whitespace()).is_some_and(|c| c.is_lowercase());
        let term = match c {
            ',' | '\u{060C}' => Some(','),
            ':' => Some(':'),
            '.' if lower_next() => None,
            '.' => Some('.'),
            // The Greek question mark: Piper's eSpeak keeps it as ';' within the sentence. The
            // Arabic semicolon too.
            ';' | '\u{037E}' | '\u{061B}' => Some(';'),
            '!' => Some('!'),
            '?' | '\u{061F}' => Some('?'),
            _ => None,
        };
        match term {
            Some(t) => flush(&mut clause, Some(t), &mut current, &mut sentences)?,
            None => clause.push(c),
        }
    }
    flush(&mut clause, None, &mut current, &mut sentences)?;
    if !current.trim().is_empty() {
        sentences.push(current.trim().to_string());
    }
    Ok(sentences)
}

/// eSpeak's language switches, "(en)…(el)", which Piper removes.
fn strip_flags(ph: &str) -> String {
    let mut out = String::with_capacity(ph.len());
    let mut depth = 0;
    for c in ph.chars() {
        match c {
            '(' => depth += 1,
            ')' if depth > 0 => depth -= 1,
            c if depth == 0 => out.push(c),
            _ => {}
        }
    }
    out
}

/// Piper's eSpeak marks an i before another vowel as palatalized ("iʲa"); ours doesn't, so add
/// it (stress marks and one space may come between).
fn palatal_i(ph: &str) -> String {
    let chars: Vec<char> = ph.chars().collect();
    let mut out = String::with_capacity(ph.len() + 8);
    for (k, &c) in chars.iter().enumerate() {
        out.push(c);
        if c != 'i' {
            continue;
        }
        let mut j = k + 1;
        if chars.get(j) == Some(&' ') {
            j += 1;
        }
        while matches!(chars.get(j), Some('ˈ' | 'ˌ')) {
            j += 1;
        }
        if matches!(chars.get(j), Some('a' | 'e' | 'i' | 'o' | 'u')) && chars.get(k + 1) != Some(&'ʲ') {
            out.push('ʲ');
        }
    }
    out
}

#[cfg(feature = "onnx")]
pub struct Voice {
    pub config: Config,
    session: Mutex<ort::session::Session>,
    _env: ort::environment::Environment,
}

#[cfg(feature = "onnx")]
impl Voice {
    /// Load ONNX Runtime from `runtime` (only the first call in a process loads it) and the voice.
    pub fn load(runtime: &Path, model: &Path, config: Config, threads: usize) -> Result<Self, Error> {
        let (env, mut builder) = crate::session_builder(runtime, threads)?;
        let session = builder.commit_from_file(model).map_err(|e| Error::Runtime(e.to_string()))?;
        Ok(Self { config, session: Mutex::new(session), _env: env })
    }

    /// The same, with the model's bytes (read from the app's bundle).
    pub fn load_bytes(runtime: &Path, model: &[u8], config: Config, threads: usize) -> Result<Self, Error> {
        let (env, mut builder) = crate::session_builder(runtime, threads)?;
        let session = builder.commit_from_memory(model).map_err(|e| Error::Runtime(e.to_string()))?;
        Ok(Self { config, session: Mutex::new(session), _env: env })
    }

    /// Speak phonemes; `length_scale` above 1 is slower. Mono samples at the config's rate.
    pub fn synth(&self, phonemes: &str, length_scale: f32) -> Result<Vec<f32>, Error> {
        let rt = |e: &dyn std::fmt::Display| Error::Runtime(e.to_string());
        let ids = self.config.ids(phonemes);
        if ids.len() <= 3 {
            return Ok(Vec::new());
        }
        let n = ids.len();
        let input = ort::value::Tensor::from_array(([1usize, n], ids)).map_err(|e| rt(&e))?;
        let lengths = ort::value::Tensor::from_array(([1usize], vec![n as i64])).map_err(|e| rt(&e))?;
        let c = &self.config;
        let scales = ort::value::Tensor::from_array(([3usize], vec![c.noise_scale, length_scale.clamp(0.3, 4.0), c.noise_w])).map_err(|e| rt(&e))?;
        let mut session = self.session.lock().unwrap_or_else(|e| e.into_inner());
        let out = if c.num_speakers > 1 {
            let sid = ort::value::Tensor::from_array(([1usize], vec![c.speaker.clamp(0, c.num_speakers as i64 - 1)])).map_err(|e| rt(&e))?;
            session.run(ort::inputs!["input" => input, "input_lengths" => lengths, "scales" => scales, "sid" => sid])
        } else {
            session.run(ort::inputs!["input" => input, "input_lengths" => lengths, "scales" => scales])
        }
        .map_err(|e| rt(&e))?;
        let (_, audio) = out["output"].try_extract_tensor::<f32>().map_err(|e| rt(&e))?;
        Ok(audio.to_vec())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONFIG: &str = r#"{"audio": {"sample_rate": 22050}, "inference": {"noise_scale": 0.5, "length_scale": 1.0, "noise_w": 0.333},
        "phoneme_id_map": {"_": [0], "^": [1], "$": [2], " ": [3], "a": [14], "ˈ": [120], "ʃ": [96], "ç": [40], "̧": [140]}}"#;

    #[test]
    fn ids_like_piper() {
        let c = Config::parse(CONFIG.as_bytes()).unwrap();
        assert_eq!(c.sample_rate, 22050);
        assert_eq!((c.noise_scale, c.length_scale, c.noise_w), (0.5, 1.0, 0.333));
        // ^ _ (each phoneme then _) $; unknown 'x' skipped; ç decomposes to c + cedilla.
        assert_eq!(c.ids("ˈaʃ xa"), vec![1, 0, 120, 0, 14, 0, 96, 0, 3, 0, 14, 0, 2]);
        assert_eq!(c.ids("ç"), vec![1, 0, 140, 0, 2]);
        assert!(Config::parse(br#"{"audio": {"sample_rate": 22050}, "phoneme_id_map": {"a": [1]}}"#).is_err());
    }

    /// BSR_PIPER_REF=file.tsv (text, then Piper's sentences joined by " | ", from its Python
    /// phonemizer): our Greek phonemes must be the same.
    #[test]
    #[ignore]
    fn reference_greek() {
        let path = std::env::var("BSR_PIPER_REF").expect("BSR_PIPER_REF");
        bsr_espeak::init(&std::env::temp_dir().join(format!("bsr-piper-ref-{}", std::process::id()))).unwrap();
        let (mut ok, mut bad) = (0, Vec::new());
        for line in std::fs::read_to_string(path).unwrap().lines() {
            let Some((text, want)) = line.split_once('\t') else { continue };
            // Where sentences break differs only at the ano teleia (a piece break for us).
            let squash = |s: &str| s.split(" | ").collect::<Vec<_>>().join(" ").trim().nfd().collect::<String>();
            let got = squash(&greek_sentences(text).unwrap().join(" | "));
            let want = squash(want);
            if got == want { ok += 1 } else { bad.push(format!("{text}\n  ours:  {got}\n  piper: {want}")) }
        }
        for b in bad.iter().take(5) {
            eprintln!("{b}");
        }
        // Piper's own eSpeak build adds a glide (iʲ) to some word-final i's before a vowel and
        // not others, by rules we don't copy; everything else matches.
        eprintln!("{ok} match, {} differ", bad.len());
        assert!(ok * 100 >= (ok + bad.len()) * 95, "{ok} match, {} differ", bad.len());
    }

    #[test]
    fn greek_clauses_and_sentences() {
        bsr_espeak::init(&std::env::temp_dir().join(format!("bsr-piper-test-{}", std::process::id()))).unwrap();
        let s = greek_sentences("Εν αρχή ην ο λόγος, και ο λόγος ην. Τι είναι; Ναι").unwrap();
        assert_eq!(s.len(), 2, "{s:?}");
        assert!(s[0].contains(", ") && s[0].ends_with('.'), "{s:?}");
        // The Greek question mark stays inside the sentence, as in Piper.
        assert!(s[1].contains("; ") && !s[1].ends_with('.'), "{s:?}");
    }
}
