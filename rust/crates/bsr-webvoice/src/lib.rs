//! The app's voices on the website (tools/build-webvoice.sh builds this for wasm32-wasip1).
//!
//! Everything the app does before and after the neural model runs is done here by the same
//! code: eSpeak NG pronunciation, splitting a verse into pieces, Kokoro tokens and voice blends,
//! Piper phoneme ids, trimming and word timing. The browser runs the models themselves with
//! ONNX Runtime Web (app/js/webvoice-worker.js), the same models the app has.
//!
//! The interface is a few C functions; requests and answers are JSON:
//! * `bsr_alloc(n)` / `bsr_free(ptr, n)`: memory for passing bytes in.
//! * `bsr_init()`: start eSpeak (its data is built in and unpacked to /data in the WASI file system).
//! * `bsr_load_voices(ptr, n)`: the Kokoro voice tables (kokoro.kvx).
//! * `bsr_call(ptr, n)`: a JSON request; returns ptr << 32 | len of the JSON answer, which stays
//!   valid until the next call.
//! * `bsr_trim(ptr, n)`: the kept range of n f32 samples, as start << 32 | end.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;

use serde_json::{json, Value};

static VOICES: Mutex<Option<bsr_kokoro::Voices>> = Mutex::new(None);
static STYLES: Mutex<Option<HashMap<String, bsr_kokoro::Style>>> = Mutex::new(None);
static PIPER: Mutex<Option<HashMap<String, bsr_kokoro::piper::Config>>> = Mutex::new(None);
static ANSWER: Mutex<Vec<u8>> = Mutex::new(Vec::new());

#[unsafe(no_mangle)]
pub extern "C" fn bsr_alloc(n: usize) -> *mut u8 {
    let mut v = Vec::<u8>::with_capacity(n.max(1));
    let p = v.as_mut_ptr();
    std::mem::forget(v);
    p
}

/// # Safety
/// `p` and `n` must come from [`bsr_alloc`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bsr_free(p: *mut u8, n: usize) {
    drop(unsafe { Vec::from_raw_parts(p, 0, n.max(1)) });
}

/// 0 when eSpeak is ready.
#[unsafe(no_mangle)]
pub extern "C" fn bsr_init() -> i32 {
    match bsr_espeak::init(Path::new("/data")) {
        Ok(()) => 0,
        Err(_) => 1,
    }
}

/// # Safety
/// `p` must point to `n` readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bsr_load_voices(p: *const u8, n: usize) -> i32 {
    let bytes = unsafe { std::slice::from_raw_parts(p, n) };
    match bsr_kokoro::Voices::parse(bytes) {
        Ok(v) => {
            *VOICES.lock().unwrap() = Some(v);
            0
        }
        Err(_) => 1,
    }
}

/// # Safety
/// `p` must point to `n` f32 samples.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bsr_trim(p: *const f32, n: usize) -> u64 {
    let samples = unsafe { std::slice::from_raw_parts(p, n) };
    let kept = bsr_kokoro::trim(samples);
    let start = if kept.is_empty() { 0 } else { (kept.as_ptr() as usize - samples.as_ptr() as usize) / 4 };
    ((start as u64) << 32) | (start + kept.len()) as u64
}

/// # Safety
/// `p` must point to `n` bytes of UTF-8 JSON.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bsr_call(p: *const u8, n: usize) -> u64 {
    let req = unsafe { std::slice::from_raw_parts(p, n) };
    let answer = match serde_json::from_slice::<Value>(req) {
        Ok(r) => call(&r).unwrap_or_else(|e| json!({ "error": e })),
        Err(e) => json!({ "error": e.to_string() }),
    };
    let mut out = ANSWER.lock().unwrap();
    *out = serde_json::to_vec(&answer).unwrap_or_default();
    ((out.as_ptr() as u64) << 32) | out.len() as u64
}

fn pieces_json(pieces: Vec<bsr_speechtext::Piece>) -> Value {
    Value::Array(pieces.into_iter().map(|p| json!({ "say": p.say, "words": p.words, "pause": p.pause })).collect())
}

/// One request: `{op, …}`.
pub fn call(r: &Value) -> Result<Value, String> {
    let s = |k: &str| r[k].as_str().unwrap_or_default();
    match s("op") {
        // A verse's pieces for a voice language: en (Kokoro), he or grc (Piper).
        "pieces" => Ok(pieces_json(match s("lang") {
            "en" => bsr_speechtext::english_pieces(s("text")),
            "he" => bsr_speechtext::hebrew_pieces(s("text")),
            "grc" => bsr_speechtext::greek_pieces(s("text"))?,
            other if bsr_speechtext::piper_espeak_lang(other).is_some() => bsr_speechtext::espeak_pieces(s("text"), other)?,
            other => return Err(format!("no voice for {other}")),
        })),
        // Kokoro: a piece's tokens, and the style row for them (the voice blend `recipe`).
        "kokoro" => {
            let ph = bsr_kokoro::phonemize(s("say"), r["british"].as_bool().unwrap_or(false)).map_err(|e| e.to_string())?;
            let mut tokens = bsr_kokoro::tokenize(&ph);
            tokens.truncate(bsr_kokoro::MAX_TOKENS);
            let recipe = s("recipe");
            let mut styles = STYLES.lock().unwrap();
            let styles = styles.get_or_insert_with(HashMap::new);
            if !styles.contains_key(recipe) {
                let voices = VOICES.lock().unwrap();
                let style = voices.as_ref().ok_or("the voice tables aren't loaded")?.blend(recipe).map_err(|e| e.to_string())?;
                styles.insert(recipe.to_string(), style);
            }
            let row = styles[recipe].row(tokens.len()).to_vec();
            Ok(json!({ "tokens": tokens, "style": row }))
        }
        // Piper: remember a voice's config (its .onnx.json), then phoneme ids for a piece.
        "piper_config" => {
            let c = bsr_kokoro::piper::Config::parse(s("json").as_bytes()).map_err(|e| e.to_string())?;
            let answer = json!({ "sampleRate": c.sample_rate, "noiseScale": c.noise_scale, "noiseW": c.noise_w });
            PIPER.lock().unwrap().get_or_insert_with(HashMap::new).insert(s("id").to_string(), c);
            Ok(answer)
        }
        "piper" => {
            let configs = PIPER.lock().unwrap();
            let c = configs.as_ref().and_then(|m| m.get(s("id"))).ok_or("that voice's config isn't loaded")?;
            Ok(json!({ "ids": c.ids(s("say")) }))
        }
        // When each word starts in a piece `ms` long.
        "times" => {
            let words: Vec<(u32, u32)> = serde_json::from_value(r["words"].clone()).map_err(|e| e.to_string())?;
            Ok(json!(bsr_speechtext::word_times(r["ms"].as_u64().unwrap_or(0) as u32, &words)))
        }
        other => Err(format!("unknown request {other}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The same requests as the website's reader makes, run natively: the answers must match the
    /// WebAssembly build's (BSR_WEBVOICE_JSON, from a run of bsr_webvoice.wasm), so the website
    /// pronounces exactly as the app does.
    #[test]
    fn same_as_the_app() {
        let dir = std::env::temp_dir().join(format!("bsr-webvoice-test-{}", std::process::id()));
        bsr_espeak::init(&dir).unwrap();
        let kvx = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../bsr-app/voices-bundle/voices/kokoro.kvx"));
        let Ok(kvx) = kvx else { return };
        *VOICES.lock().unwrap() = Some(bsr_kokoro::Voices::parse(&kvx).unwrap());
        let en = call(&json!({"op": "pieces", "lang": "en", "text": "In the beginning God created the heaven and the earth. And the earth was without form, and void; and darkness was upon the face of the deep."})).unwrap();
        let en_tok: Vec<Value> = en.as_array().unwrap().iter().map(|pc| {
            let k = call(&json!({"op": "kokoro", "say": pc["say"], "british": true, "recipe": "bm_george"})).unwrap();
            json!({"tokens": k["tokens"], "style0": k["style"].as_array().unwrap()[..3]})
        }).collect();
        let he = call(&json!({"op": "pieces", "lang": "he", "text": "מִזְמֹ֥ור לְדָוִ֑ד יְהוָ֥ה רֹ֝עִ֗י לֹ֣א אֶחְסָֽר׃"})).unwrap();
        let grc = call(&json!({"op": "pieces", "lang": "grc", "text": "Ἐν ἀρχῇ ἦν ὁ λόγος, καὶ ὁ λόγος ἦν πρὸς τὸν θεόν, καὶ θεὸς ἦν ὁ λόγος."})).unwrap();
        let times = call(&json!({"op": "times", "ms": 3000, "words": en[0]["words"]})).unwrap();
        assert!(!en_tok.is_empty() && !he.as_array().unwrap().is_empty() && !grc.as_array().unwrap().is_empty());
        if let Ok(path) = std::env::var("BSR_WEBVOICE_JSON") {
            let wasm: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
            assert_eq!(wasm["en"], en);
            // Tokens exactly; the style values as the f32 they are (JSON prints them differently).
            let f32s = |v: &Value| v.as_array().unwrap().iter().map(|x| x.as_f64().unwrap() as f32).collect::<Vec<_>>();
            for (w, n) in wasm["enTok"].as_array().unwrap().iter().zip(&en_tok) {
                assert_eq!(w["tokens"], n["tokens"]);
                assert_eq!(f32s(&w["style0"]), f32s(&n["style0"]));
            }
            assert_eq!(wasm["enTok"].as_array().unwrap().len(), en_tok.len());
            assert_eq!(wasm["he"], he);
            assert_eq!(wasm["grc"], grc);
            assert_eq!(wasm["times"], times);
        }
        let _ = std::fs::remove_dir_all(dir);
    }
}
