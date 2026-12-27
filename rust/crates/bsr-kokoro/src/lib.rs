//! Kokoro neural voices (Kokoro-82M v1.0, Apache-2.0): text → eSpeak IPA phonemes → tokens →
//! 24 kHz audio, with ONNX Runtime loaded at run time from a library file (so the app builds and
//! runs without it, and Kokoro is only there once a voice pack is installed).
//!
//! A voice is a style table (510 rows × 256 floats, one row per input length). A blend is the
//! weighted average of tables, written as a recipe like `am_michael:60,bm_george:40`.
//!
//! Phonemes follow the `phonemizer` package with punctuation kept, as `kokoro-onnx` uses it, so
//! the voices sound as they did in the auditions (tools/kokoro-mix.py).

#[cfg(feature = "onnx")]
use std::path::Path;
#[cfg(feature = "onnx")]
use std::sync::Mutex;

mod vocab;
pub mod piper;
pub mod zh;

pub const SAMPLE_RATE: u32 = 24_000;
/// Tokens per call (the model's context is 512, with a pad token at each end).
pub const MAX_TOKENS: usize = 510;
const ROWS: usize = 510;
const DIM: usize = 256;
const VOICES_MAGIC: &[u8; 4] = b"KVX1";

#[derive(Debug)]
pub enum Error {
    Espeak(String),
    Runtime(String),
    Voice(String),
    Format(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Espeak(e) => write!(f, "pronunciation: {e}"),
            Error::Runtime(e) => write!(f, "neural voice: {e}"),
            Error::Voice(e) => write!(f, "{e}"),
            Error::Format(e) => write!(f, "voice data: {e}"),
        }
    }
}
impl std::error::Error for Error {}

// ---------- text → phonemes → tokens ----------

/// phonemizer's default punctuation marks.
const MARKS: &str = ";:,.!?¡¿—…\"«»“”(){}[]";

fn is_mark(c: char) -> bool {
    MARKS.contains(c)
}

/// One chunk's phonemes, tidied as phonemizer does: clauses joined, eSpeak's `_` separators and
/// language-switch flags like `(fr)` removed; every word followed by one space.
fn chunk_phonemes(text: &str, lang: &str) -> Result<String, Error> {
    let raw = bsr_espeak::text_to_ipa(text, lang).map_err(|e| Error::Espeak(e.to_string()))?;
    let mut line = raw.trim().replace('\n', " ").replace("  ", " ");
    // Language switches: "(fr)…(en)". Remove the flags (Kokoro would read them as letters).
    while let Some(a) = line.find('(') {
        let Some(b) = line[a..].find(')') else { break };
        line.replace_range(a..a + b + 1, "");
    }
    let mut out = String::new();
    for word in line.split(' ') {
        out.push_str(&word.trim().replace('_', ""));
        out.push(' ');
    }
    Ok(out)
}

/// IPA phonemes for `text` (American English, or British with `british`), punctuation kept.
pub fn phonemize(text: &str, british: bool) -> Result<String, Error> {
    let lang = if british { "en" } else { "en-us" };
    let text = text.trim();
    // Split into runs of text and runs of marks (with the spaces around them), as
    // phonemizer's Punctuation.preserve does, phonemize the text, and put the marks back.
    let mut pieces: Vec<(bool, String)> = Vec::new(); // (is_mark, text)
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        // A mark group: optional spaces, marks, optional spaces, repeated.
        let mut j = i;
        let mut saw_mark = false;
        loop {
            let mut k = j;
            while k < chars.len() && chars[k].is_whitespace() {
                k += 1;
            }
            let m0 = k;
            while k < chars.len() && is_mark(chars[k]) {
                k += 1;
            }
            if k == m0 {
                break;
            }
            while k < chars.len() && chars[k].is_whitespace() {
                k += 1;
            }
            saw_mark = true;
            j = k;
        }
        if saw_mark {
            pieces.push((true, chars[i..j].iter().collect()));
            i = j;
        } else {
            let start = i;
            i += 1;
            while i < chars.len() {
                // Stop where a mark group starts (spaces then a mark, or a mark).
                let mut k = i;
                while k < chars.len() && chars[k].is_whitespace() {
                    k += 1;
                }
                if k < chars.len() && is_mark(chars[k]) {
                    break;
                }
                i += 1;
            }
            pieces.push((false, chars[start..i].iter().collect()));
        }
    }
    let mut out = String::new();
    for (n, (mark, s)) in pieces.iter().enumerate() {
        if *mark {
            // Marks join the words around them; a mark at the end keeps a trailing space.
            if out.ends_with(' ') {
                out.pop();
            }
            out.push_str(s);
            if n == pieces.len() - 1 && !s.ends_with(' ') {
                out.push(' ');
            }
        } else if !s.trim().is_empty() {
            out.push_str(&chunk_phonemes(s, lang)?);
        }
    }
    let known: String = out.chars().filter(|c| vocab::VOCAB.iter().any(|(v, _)| v == c)).collect();
    Ok(known.trim().to_string())
}

/// Token ids for phonemes (unknown symbols are skipped), at most [`MAX_TOKENS`].
pub fn tokenize(phonemes: &str) -> Vec<i64> {
    phonemes
        .chars()
        .filter_map(|c| vocab::VOCAB.iter().find(|(v, _)| *v == c).map(|(_, id)| *id))
        .take(MAX_TOKENS)
        .collect()
}

/// Split text into sentences (each spoken separately: shorter waits, natural sentence ends).
/// Sentences too long for one call are split at commas, then between words.
pub fn sentences(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        cur.push(c);
        if matches!(c, '.' | '!' | '?') {
            while let Some(&q) = chars.peek() {
                if matches!(q, '”' | '"' | '’' | '\'' | ')' | '.' | '!' | '?') {
                    cur.push(q);
                    chars.next();
                } else {
                    break;
                }
            }
            if chars.peek().is_none_or(|q| q.is_whitespace()) {
                out.push(std::mem::take(&mut cur));
            }
        }
    }
    out.push(cur);
    let mut fitted = Vec::new();
    for s in out.into_iter().map(|s| s.trim().to_string()).filter(|s| s.chars().any(char::is_alphanumeric)) {
        split_long(&s, &mut fitted);
    }
    fitted
}

/// About 400 characters of English make ~510 phonemes; stay well under.
const MAX_CHARS: usize = 300;

fn split_long(s: &str, out: &mut Vec<String>) {
    if s.chars().count() <= MAX_CHARS {
        out.push(s.to_string());
        return;
    }
    let cut = |sep: &[char]| -> Option<usize> {
        let mid = s.char_indices().nth(MAX_CHARS)?.0;
        s[..mid].rfind(sep).map(|i| i + s[i..].chars().next().unwrap().len_utf8())
    };
    let at = cut(&[',', ';', ':', '—']).filter(|&i| i > 40).or_else(|| cut(&[' '])).unwrap_or(s.len());
    let (a, b) = s.split_at(at);
    out.push(a.trim().to_string());
    if !b.trim().is_empty() {
        split_long(b.trim(), out);
    }
}

// ---------- voices and blends ----------

/// A voice (or blend) ready to speak: 510 rows of 256 floats.
#[derive(Clone)]
pub struct Style(Vec<f32>);

impl Style {
    /// The row the model takes for an input of `tokens` tokens.
    pub fn row(&self, tokens: usize) -> &[f32] {
        let r = tokens.min(ROWS - 1);
        &self.0[r * DIM..(r + 1) * DIM]
    }
}

/// The voice tables of a voice pack.
pub struct Voices {
    names: Vec<String>,
    tables: Vec<Vec<f32>>,
}

/// `am_michael:60,bm_george:40` → [("am_michael", 0.6), ("bm_george", 0.4)]. A bare name is 100%.
pub fn parse_recipe(recipe: &str) -> Result<Vec<(String, f32)>, Error> {
    let mut parts = Vec::new();
    for item in recipe.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let (name, w) = item.split_once(':').unwrap_or((item, "1"));
        let w: f32 = w.trim().parse().map_err(|_| Error::Voice(format!("Bad weight in voice mix: {item}")))?;
        if !w.is_finite() || w < 0.0 {
            return Err(Error::Voice(format!("Bad weight in voice mix: {item}")));
        }
        if w > 0.0 {
            parts.push((name.trim().to_string(), w));
        }
    }
    let total: f32 = parts.iter().map(|p| p.1).sum();
    if parts.is_empty() || total <= 0.0 || parts.len() > 8 {
        return Err(Error::Voice(format!("A voice mix needs one to eight voices: {recipe}")));
    }
    Ok(parts.into_iter().map(|(n, w)| (n, w / total)).collect())
}

impl Voices {
    /// `KVX1` | u32 LE count | count × (u8 length, name) | count × 510×256 f32 LE.
    pub fn parse(bytes: &[u8]) -> Result<Self, Error> {
        let bad = || Error::Format("damaged voice table".into());
        if bytes.len() < 8 || &bytes[..4] != VOICES_MAGIC {
            return Err(bad());
        }
        let count = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
        if count == 0 || count > 1000 {
            return Err(bad());
        }
        let mut at = 8;
        let mut names = Vec::with_capacity(count);
        for _ in 0..count {
            let n = *bytes.get(at).ok_or_else(bad)? as usize;
            let name = bytes.get(at + 1..at + 1 + n).ok_or_else(bad)?;
            names.push(String::from_utf8(name.to_vec()).map_err(|_| bad())?);
            at += 1 + n;
        }
        let size = ROWS * DIM * 4;
        if bytes.len() != at + count * size {
            return Err(bad());
        }
        let tables = (0..count)
            .map(|i| {
                bytes[at + i * size..at + (i + 1) * size]
                    .chunks_exact(4)
                    .map(|b| f32::from_le_bytes(b.try_into().unwrap()))
                    .collect()
            })
            .collect();
        Ok(Self { names, tables })
    }

    /// Build the file from (name, 510×256 floats) pairs.
    pub fn to_bytes(voices: &[(String, Vec<f32>)]) -> Result<Vec<u8>, Error> {
        let mut out = VOICES_MAGIC.to_vec();
        out.extend((voices.len() as u32).to_le_bytes());
        for (name, t) in voices {
            if name.is_empty() || name.len() > 255 || t.len() != ROWS * DIM {
                return Err(Error::Format(format!("voice {name} has the wrong shape")));
            }
            out.push(name.len() as u8);
            out.extend(name.as_bytes());
        }
        for (_, t) in voices {
            for v in t {
                out.extend(v.to_le_bytes());
            }
        }
        Ok(out)
    }

    pub fn names(&self) -> &[String] {
        &self.names
    }

    /// The weighted average of the voices in `recipe` (see [`parse_recipe`]).
    pub fn blend(&self, recipe: &str) -> Result<Style, Error> {
        let parts = parse_recipe(recipe)?;
        let mut acc = vec![0f64; ROWS * DIM];
        for (name, w) in &parts {
            let i = self.names.iter().position(|n| n == name).ok_or_else(|| Error::Voice(format!("No voice called {name} in the voice pack.")))?;
            for (a, v) in acc.iter_mut().zip(&self.tables[i]) {
                *a += *v as f64 * *w as f64;
            }
        }
        Ok(Style(acc.into_iter().map(|v| v as f32).collect()))
    }
}

/// Read voices from Kokoro's `voices-v1.0.bin` (an uncompressed NumPy .npz: a zip of `NAME.npy`
/// files, each float32 of shape (510, 1, 256)). `keep` picks voices by name; empty keeps all.
/// For building voice packs (the CLI); the app reads the [`Voices`] format.
pub fn voices_from_npz(bytes: &[u8], keep: &[&str]) -> Result<Vec<(String, Vec<f32>)>, Error> {
    let bad = |m: &str| Error::Format(format!("voices file: {m}"));
    let u16_at = |i: usize| bytes.get(i..i + 2).map(|b| u16::from_le_bytes([b[0], b[1]]) as usize);
    let u32_at = |i: usize| bytes.get(i..i + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()) as usize);
    // End of central directory record (no comment expected, but search back a little anyway).
    let eocd = (0..bytes.len().saturating_sub(21)).rev().take(70_000).find(|&i| bytes[i..].starts_with(b"PK\x05\x06")).ok_or_else(|| bad("not a zip"))?;
    let count = u16_at(eocd + 10).ok_or_else(|| bad("truncated"))?;
    let mut at = u32_at(eocd + 16).ok_or_else(|| bad("truncated"))?;
    let mut out = Vec::new();
    for _ in 0..count {
        if !bytes.get(at..).is_some_and(|b| b.starts_with(b"PK\x01\x02")) {
            return Err(bad("damaged directory"));
        }
        let method = u16_at(at + 10).ok_or_else(|| bad("truncated"))?;
        let size = u32_at(at + 20).ok_or_else(|| bad("truncated"))?;
        let (nlen, xlen, clen) = (u16_at(at + 28).unwrap_or(0), u16_at(at + 30).unwrap_or(0), u16_at(at + 32).unwrap_or(0));
        let local = u32_at(at + 42).ok_or_else(|| bad("truncated"))?;
        let name = String::from_utf8_lossy(bytes.get(at + 46..at + 46 + nlen).ok_or_else(|| bad("truncated"))?).into_owned();
        at += 46 + nlen + xlen + clen;
        let voice = name.trim_end_matches(".npy").to_string();
        if !keep.is_empty() && !keep.contains(&voice.as_str()) {
            continue;
        }
        if method != 0 {
            return Err(bad("compressed entries aren't supported"));
        }
        let start = local + 30 + u16_at(local + 26).unwrap_or(0) + u16_at(local + 28).unwrap_or(0);
        let npy = bytes.get(start..start + size).ok_or_else(|| bad("truncated"))?;
        // .npy: magic, version, header length, header (dict), data.
        if !npy.starts_with(b"\x93NUMPY") {
            return Err(bad("not a .npy entry"));
        }
        let (hlen, hstart) = if npy[6] == 1 { (u16::from_le_bytes([npy[8], npy[9]]) as usize, 10) } else { (u32_at(start + 8).unwrap_or(0), 12) };
        let header = String::from_utf8_lossy(&npy[hstart..hstart + hlen]);
        if !header.contains("'<f4'") || !header.contains("(510, 1, 256)") || header.contains("'fortran_order': True") {
            return Err(bad(&format!("{voice} isn't float32 510×1×256")));
        }
        let data = &npy[hstart + hlen..];
        if data.len() != ROWS * DIM * 4 {
            return Err(bad(&format!("{voice} has the wrong size")));
        }
        out.push((voice, data.chunks_exact(4).map(|b| f32::from_le_bytes(b.try_into().unwrap())).collect()));
    }
    if let Some(missing) = keep.iter().find(|k| !out.iter().any(|(n, _)| n == *k)) {
        return Err(bad(&format!("no voice {missing}")));
    }
    Ok(out)
}

// ---------- the model ----------

#[cfg(feature = "onnx")]
pub struct Model {
    session: Mutex<ort::session::Session>,
    _env: ort::environment::Environment,
}

#[cfg(feature = "onnx")]
impl Model {
    /// Load ONNX Runtime from `runtime` (a libonnxruntime file; only the first call in a process
    /// loads it) and the Kokoro model from `model`.
    pub fn load(runtime: &Path, model: &Path, threads: usize) -> Result<Self, Error> {
        let (env, mut builder) = session_builder(runtime, threads)?;
        let session = builder.commit_from_file(model).map_err(|e| Error::Runtime(e.to_string()))?;
        Ok(Self { session: Mutex::new(session), _env: env })
    }

    /// The same, with the model's bytes (read from the app's bundle).
    pub fn load_bytes(runtime: &Path, model: &[u8], threads: usize) -> Result<Self, Error> {
        let (env, mut builder) = session_builder(runtime, threads)?;
        let session = builder.commit_from_memory(model).map_err(|e| Error::Runtime(e.to_string()))?;
        Ok(Self { session: Mutex::new(session), _env: env })
    }

    /// Speak `tokens` (from [`tokenize`]) in `style`; `speed` 1.0 is the voice's own pace.
    /// Returns mono samples at [`SAMPLE_RATE`].
    pub fn synth(&self, tokens: &[i64], style: &Style, speed: f32) -> Result<Vec<f32>, Error> {
        let rt = |e: &dyn std::fmt::Display| Error::Runtime(e.to_string());
        if tokens.is_empty() {
            return Ok(Vec::new());
        }
        let tokens = &tokens[..tokens.len().min(MAX_TOKENS)];
        let mut ids = Vec::with_capacity(tokens.len() + 2);
        ids.push(0i64);
        ids.extend_from_slice(tokens);
        ids.push(0);
        let n = ids.len();
        let t = ort::value::Tensor::from_array(([1usize, n], ids)).map_err(|e| rt(&e))?;
        let s = ort::value::Tensor::from_array(([1usize, DIM], style.row(tokens.len()).to_vec())).map_err(|e| rt(&e))?;
        let v = ort::value::Tensor::from_array(([1usize], vec![speed.clamp(0.5, 2.0)])).map_err(|e| rt(&e))?;
        let mut session = self.session.lock().unwrap_or_else(|e| e.into_inner());
        let out = session.run(ort::inputs!["tokens" => t, "style" => s, "speed" => v]).map_err(|e| rt(&e))?;
        let (_, audio) = out["audio"].try_extract_tensor::<f32>().map_err(|e| rt(&e))?;
        Ok(audio.to_vec())
    }
}

/// ONNX Runtime from `runtime` (only the first call in a process loads it), and a session builder.
/// ONNX Runtime allows one environment per process: made on first use, then shared by every voice.
#[cfg(feature = "onnx")]
static ENV: std::sync::Mutex<Option<ort::environment::Environment>> = std::sync::Mutex::new(None);

#[cfg(feature = "onnx")]
pub(crate) fn session_builder(runtime: &Path, threads: usize) -> Result<(ort::environment::Environment, ort::session::builder::SessionBuilder), Error> {
    let rt = |e: &dyn std::fmt::Display| Error::Runtime(e.to_string());
    let env = {
        let mut slot = ENV.lock().unwrap_or_else(|e| e.into_inner());
        match slot.as_ref() {
            Some(env) => env.clone(),
            None => {
                let env = ort::init_from(runtime).map_err(|e| rt(&e))?.with_name("bsr-voices").build().map_err(|e| rt(&e))?;
                *slot = Some(env.clone());
                env
            }
        }
    };
    let builder = ort::session::Session::builder(&env).map_err(|e| rt(&e))?.with_intra_threads(threads.max(1)).map_err(|e| rt(&e))?;
    Ok((env, builder))
}

/// Cut the near-silence at both ends (Kokoro leaves a little), keeping 20 ms of margin.
pub fn trim(samples: &[f32]) -> &[f32] {
    let n = (SAMPLE_RATE / 100) as usize; // 10 ms
    let loud = |w: &[f32]| (w.iter().map(|s| s * s).sum::<f32>() / w.len() as f32).sqrt() > 0.01;
    let frames: Vec<bool> = samples.chunks(n).map(loud).collect();
    let (Some(a), Some(b)) = (frames.iter().position(|&l| l), frames.iter().rposition(|&l| l)) else {
        return &samples[..0];
    };
    let start = (a.saturating_sub(2)) * n;
    let end = ((b + 3) * n).min(samples.len());
    &samples[start..end]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn start() {
        let dir = std::env::temp_dir().join(format!("bsr-kokoro-test-{}", std::process::id()));
        bsr_espeak::init(&dir).unwrap();
    }

    /// How long eSpeak takes per verse (run by hand: cargo test -p bsr-kokoro --release espeak_time -- --ignored --nocapture).
    #[test]
    #[ignore]
    fn espeak_time() {
        start();
        let verse = "In the beginning was the Word, and the Word was with God, and the Word was God. The same was in the beginning with God.";
        phonemize(verse, false).unwrap();
        let t = std::time::Instant::now();
        for _ in 0..200 { phonemize(verse, false).unwrap(); }
        println!("eSpeak: {:.2} ms per verse", t.elapsed().as_secs_f64() * 1000.0 / 200.0);
    }

    #[test]
    fn phonemes_like_phonemizer() {
        start();
        // Expected values printed by kokoro-onnx 0.4.7 (phonemizer-fork 3.3.1, eSpeak NG 1.52).
        assert_eq!(phonemize("The Lord is my shepherd", false).unwrap(), "ðə lˈɔːɹd ɪz maɪ ʃˈɛpɚd");
        assert_eq!(phonemize("The Lord is my shepherd", true).unwrap(), "ðə lˈɔːd ɪz maɪ ʃˈɛpəd");
        assert_eq!(
            tokenize(&phonemize("The Lord is my shepherd; I shall not want.", false).unwrap()),
            [81, 83, 16, 54, 156, 76, 158, 123, 46, 16, 102, 68, 16, 55, 43, 102, 16, 131, 156, 86, 58, 85, 46, 1, 16, 43, 102, 131, 157, 70, 54, 16, 56, 157, 69, 158, 62, 16, 65, 156, 76, 56, 62, 4]
        );
    }

    #[test]
    fn tokens_and_sentences() {
        assert_eq!(tokenize("ðə ."), vec![81, 83, 16, 4]);
        assert_eq!(tokenize(&"a".repeat(600)).len(), MAX_TOKENS);
        assert_eq!(
            sentences("He said, “Let there be light.” And there was light. Amen"),
            ["He said, “Let there be light.”", "And there was light.", "Amen"]
        );
        assert_eq!(sentences("Mr. Smith"), ["Mr.", "Smith"]);
        let long = "word, ".repeat(100);
        let parts = sentences(&long);
        assert!(parts.len() > 1 && parts.iter().all(|p| p.chars().count() <= MAX_CHARS), "{parts:?}");
        assert!(sentences("  …  ").is_empty());
    }

    #[test]
    fn recipes_and_blends() {
        assert_eq!(parse_recipe("a:60, b:40").unwrap(), [("a".to_string(), 0.6), ("b".to_string(), 0.4)]);
        assert_eq!(parse_recipe("a").unwrap(), [("a".to_string(), 1.0)]);
        assert!(parse_recipe("a:x").is_err() && parse_recipe("").is_err() && parse_recipe("a:0").is_err() && parse_recipe("a:-1").is_err());
        let t = |v: f32| vec![v; ROWS * DIM];
        let bytes = Voices::to_bytes(&[("a".into(), t(1.0)), ("b".into(), t(3.0))]).unwrap();
        let voices = Voices::parse(&bytes).unwrap();
        assert_eq!(voices.names(), ["a", "b"]);
        let mix = voices.blend("a:75,b:25").unwrap();
        assert!((mix.row(10)[0] - 1.5).abs() < 1e-6);
        assert!(voices.blend("c").is_err());
        assert!(Voices::parse(&bytes[..bytes.len() - 1]).is_err());
    }

    #[test]
    fn trims_silence() {
        let mut s = vec![0.0f32; 24000];
        s[12000..12480].iter_mut().for_each(|v| *v = 0.5);
        let t = trim(&s);
        assert!(t.len() >= 480 && t.len() < 480 + 240 * 6, "{}", t.len());
        assert!(trim(&[0.0; 1000]).is_empty());
    }

    /// Compare with the reference on many verses: BSR_PHONEME_REF=file.json (pairs of
    /// [text, phonemes] from kokoro-onnx). `cargo test -p bsr-kokoro reference -- --ignored`
    #[test]
    #[ignore]
    fn reference_phonemes() {
        start();
        let path = std::env::var("BSR_PHONEME_REF").expect("BSR_PHONEME_REF");
        let pairs: Vec<(String, String, bool)> = parse_ref(&std::fs::read_to_string(path).unwrap());
        let mut bad = 0;
        for (text, want, british) in &pairs {
            let got = phonemize(text, *british).unwrap();
            if &got != want {
                bad += 1;
                if bad <= 10 {
                    eprintln!("TEXT {text}\n want {want}\n  got {got}");
                }
            }
        }
        eprintln!("{} of {} differ", bad, pairs.len());
        assert_eq!(bad, 0);
    }

    /// Lines: text \t phonemes \t gb|us
    fn parse_ref(s: &str) -> Vec<(String, String, bool)> {
        s.lines()
            .filter_map(|l| {
                let mut f = l.split('\t');
                Some((f.next()?.to_string(), f.next()?.to_string(), f.next()? == "gb"))
            })
            .collect()
    }

    /// Speak with the real model: BSR_KOKORO=dir with kokoro-v1.0.int8.onnx and voices-v1.0.bin,
    /// BSR_ORT=libonnxruntime.so. Writes /tmp-like scratch WAV to BSR_KOKORO_WAV if set.
    #[test]
    #[ignore]
    fn speaks_with_the_model() {
        start();
        let dir = std::path::PathBuf::from(std::env::var("BSR_KOKORO").expect("BSR_KOKORO"));
        let model = Model::load(Path::new(&std::env::var("BSR_ORT").expect("BSR_ORT")), &dir.join("kokoro-v1.0.int8.onnx"), 4).unwrap();
        let npz = std::fs::read(dir.join("voices-v1.0.bin")).unwrap();
        let picked = voices_from_npz(&npz, &["am_michael", "bm_george"]).unwrap();
        let voices = Voices::parse(&Voices::to_bytes(&picked).unwrap()).unwrap();
        let style = voices.blend("am_michael:60,bm_george:40").unwrap();
        let t0 = std::time::Instant::now();
        let audio = model.synth(&tokenize(&phonemize("The Lord is my shepherd; I shall not want.", false).unwrap()), &style, 1.0).unwrap();
        let secs = audio.len() as f32 / SAMPLE_RATE as f32;
        eprintln!("{secs:.2} s of audio in {:.2} s", t0.elapsed().as_secs_f32());
        assert!(secs > 1.5 && secs < 6.0);
        assert!(audio.iter().any(|v| v.abs() > 0.1));
        if let Ok(out) = std::env::var("BSR_KOKORO_WAV") {
            let mut wav = Vec::new();
            let data = audio.len() as u32 * 2;
            wav.extend(b"RIFF"); wav.extend((36 + data).to_le_bytes()); wav.extend(b"WAVEfmt ");
            wav.extend(16u32.to_le_bytes()); wav.extend(1u16.to_le_bytes()); wav.extend(1u16.to_le_bytes());
            wav.extend(SAMPLE_RATE.to_le_bytes()); wav.extend((SAMPLE_RATE * 2).to_le_bytes());
            wav.extend(2u16.to_le_bytes()); wav.extend(16u16.to_le_bytes()); wav.extend(b"data"); wav.extend(data.to_le_bytes());
            for s in &audio { wav.extend(((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()); }
            std::fs::write(out, wav).unwrap();
        }
    }
}
