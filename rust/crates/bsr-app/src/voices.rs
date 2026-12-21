//! The voices built into the app (listed in `voices/voices.json`): English and Mandarin from
//! Kokoro, Hebrew, Greek and the other languages from Piper. Nothing is downloaded and no system speech service is used.
//!
//! The voice files ship with the app: on Android stored uncompressed in the APK and read in
//! place (the APK's signature covers them); on desktop in the app's resources. Each model is
//! loaded the first time its voice speaks.
//!
//! A verse is spoken piece by piece (a sentence, or for Hebrew up to a pause): the first piece
//! plays while the next is made, and the following verse's first piece is made in advance, so
//! there's little wait between verses. Word highlighting times are spread over each piece by word
//! length.

use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};

use serde_json::{json, Value};

use crate::audio;
use crate::speech::{voice_lang, Style};
use bsr_speechtext::{english_pieces, english_pieces_quick_start, espeak_pieces, greek_pieces, hebrew_pieces, mandarin_pieces, word_times, Piece};
#[cfg(test)]
use bsr_speechtext::greek_for_piper;

/// The voice list, built in at compile time (the files it names are in the bundle).
const MANIFEST: &str = include_str!("../../../../voices/voices.json");
/// Voice ids saved by 0.3.1 carried this prefix.
const OLD_PREFIX: &str = "kokoro:";

/// Where the voice files are.
#[derive(Debug)]
pub enum Source {
    /// A folder (desktop resources, or a development bundle).
    Dir(PathBuf),
    /// Inside the APK: each file's (offset, length).
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    Apk { apk: PathBuf, files: HashMap<String, (u64, u64)> },
}

impl Source {
    fn read(&self, name: &str) -> Result<Vec<u8>, String> {
        let bad = |e: &dyn std::fmt::Display| format!("Couldn't read the voice file {name}: {e}");
        if name.contains('/') || name.contains('\\') || name.starts_with('.') {
            return Err(bad(&"bad name"));
        }
        match self {
            Source::Dir(dir) => std::fs::read(dir.join(name)).map_err(|e| bad(&e)),
            Source::Apk { apk, files } => {
                let &(off, len) = files.get(name).ok_or_else(|| bad(&"not in the app"))?;
                read_range(apk, off, len).map_err(|e| bad(&e))
            }
        }
    }

    fn has(&self, name: &str) -> bool {
        match self {
            Source::Dir(dir) => !name.contains(['/', '\\']) && dir.join(name).is_file(),
            Source::Apk { files, .. } => files.contains_key(name),
        }
    }
}

/// `len` bytes at `off` in a file (a voice inside the APK or inside an added voice pack).
fn read_range(path: &Path, off: u64, len: u64) -> std::io::Result<Vec<u8>> {
    let mut f = std::fs::File::open(path)?;
    f.seek(SeekFrom::Start(off))?;
    let mut buf = vec![0; usize::try_from(len).map_err(std::io::Error::other)?];
    f.read_exact(&mut buf)?;
    Ok(buf)
}

/// Which engine a voice uses, and how.
#[derive(Clone, Debug, PartialEq)]
enum Engine {
    Kokoro { recipe: String, pitch: f32, speed: f32, british: bool },
    /// Kokoro's Mandarin voices: the same model, their own voice table and pronunciation data.
    Mandarin { recipe: String, speed: f32 },
    Piper { id: String, length_scale: f32 },
}

struct Current {
    id: u64,
    cancel: Arc<AtomicBool>,
}

/// A piece ready to play: samples at `rate` (raised with the pitch) and [(ms, word number)].
#[derive(Clone)]
struct Spoken {
    samples: Vec<f32>,
    rate: u32,
    words: Vec<(u32, u32)>,
}

impl Spoken {
    fn secs(&self) -> f32 {
        self.samples.len() as f32 / self.rate.max(1) as f32
    }
}

struct KokoroLoaded {
    model: Arc<bsr_kokoro::Model>,
    voices: bsr_kokoro::Voices,
}

struct MandarinLoaded {
    model: Arc<bsr_kokoro::Model>,
    voices: bsr_kokoro::Voices,
    zh: bsr_kokoro::zh::Zh,
}

pub struct Voices {
    manifest: Value,
    source: Mutex<Option<Arc<Source>>>,
    /// Voice files from added voice packs (`.bsv`): name → (pack, offset, length).
    added: Mutex<HashMap<String, (PathBuf, u64, u64)>>,
    espeak_dir: PathBuf,
    runtimes: Vec<PathBuf>,
    /// The Kokoro model, shared by the English and Mandarin voices.
    kokoro_model: Mutex<Option<Arc<bsr_kokoro::Model>>>,
    kokoro: Mutex<Option<Arc<KokoroLoaded>>>,
    mandarin: Mutex<Option<Arc<MandarinLoaded>>>,
    piper: Mutex<HashMap<String, Arc<bsr_kokoro::piper::Voice>>>,
    current: Mutex<Option<Current>>,
    /// Pieces made ahead, for the following verses.
    ahead: Arc<(Mutex<Ahead>, Condvar)>,
    /// Tells the last verse's worker to stop making pieces ahead.
    making_ahead: Mutex<Option<Arc<AtomicBool>>>,
    output: Arc<audio::Output>,
    /// One voice loads at a time (a warm-up and the first verse may both want it).
    loading: Mutex<()>,
    /// How fast the natural English voices make speech here: (seconds of sound, seconds spent).
    english_pace: Arc<Mutex<(f32, f32)>>,
}

/// The natural English voice is too slow for this device when, over this much speech, it makes
/// less than `SLOW_PACE` seconds of sound per second: listening would keep pausing.
const SLOW_AFTER_SECS: f32 = 20.0;
const SLOW_PACE: f32 = 0.9;

/// How much of the following verses to have ready while one is read (seconds of sound).
const AHEAD_SECS: f32 = 20.0;

/// Pieces made ahead, by key (voice settings + text), and those being made now.
#[derive(Default)]
struct Ahead {
    ready: HashMap<String, Spoken>,
    making: std::collections::HashSet<String>,
}

impl Voices {
    /// `espeak_dir`: where eSpeak NG's pronunciation data is unpacked (it's used for phonemes
    /// only, never heard); `runtimes`: where to look for ONNX Runtime; `source`: the voice files
    /// (on Android found later, see [`Voices::set_source`]).
    pub fn new(espeak_dir: PathBuf, runtimes: Vec<PathBuf>, source: Option<Source>) -> Self {
        Voices {
            manifest: serde_json::from_str(MANIFEST).expect("voices/voices.json"),
            source: Mutex::new(source.map(Arc::new)),
            added: Mutex::default(),
            espeak_dir,
            runtimes,
            kokoro_model: Mutex::default(),
            kokoro: Mutex::default(),
            mandarin: Mutex::default(),
            piper: Mutex::default(),
            current: Mutex::default(),
            ahead: Arc::default(),
            making_ahead: Mutex::default(),
            output: Arc::default(),
            loading: Mutex::default(),
            english_pace: Arc::default(),
        }
    }

    pub fn has_source(&self) -> bool {
        self.source.lock().unwrap().is_some()
    }

    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    pub fn set_source(&self, source: Source) {
        *self.source.lock().unwrap() = Some(Arc::new(source));
    }

    /// Can this text language be read aloud?
    pub fn speaks(&self, lang: &str) -> bool {
        !self.list(lang).is_empty()
    }

    /// The voices for a text language that this app has the files for (built in, or from an
    /// added voice pack): `[{id, name}]`.
    pub fn list(&self, lang: &str) -> Vec<Value> {
        let vl = voice_lang(lang);
        let entry = |p: &Value| Some(json!({ "id": p["id"].as_str()?, "name": p["name"].as_str()? }));
        // Piper voices of this language (for English: the fast voice, after the natural ones).
        let piper = || -> Vec<Value> {
            self.manifest["piper"].as_array().into_iter().flatten()
                .filter(|p| p["lang"] == vl && self.has_files(&[&p["model"], &p["config"]]))
                .filter_map(entry).collect()
        };
        if vl == "en" {
            let en = &self.manifest["english"];
            let mut out: Vec<Value> = if self.has_files(&[&en["model"], &en["voices"]]) {
                en["presets"].as_array().into_iter().flatten().filter_map(entry).collect()
            } else {
                vec![]
            };
            out.extend(piper());
            return out;
        }
        if vl == "zh" {
            let zh = &self.manifest["mandarin"];
            if !self.has_files(&[&zh["model"], &zh["voices"], &zh["g2p"]]) {
                return vec![];
            }
            return zh["presets"].as_array().into_iter().flatten().filter_map(entry).collect();
        }
        piper()
    }

    /// Does this app have all these voice files (built in or added)?
    pub fn has_all(&self, names: &[Value]) -> bool {
        self.has_files(&names.iter().collect::<Vec<_>>())
    }

    fn has_files(&self, names: &[&Value]) -> bool {
        let added = self.added.lock().unwrap();
        let source = self.source.lock().unwrap();
        names.iter().all(|n| {
            let Some(n) = n.as_str() else { return false };
            added.contains_key(n) || source.as_ref().is_some_and(|s| s.has(n))
        })
    }

    /// Every voice file this app knows, with its SHA-256 (voice packs are checked against it).
    pub fn pins(&self) -> HashMap<String, String> {
        bsr_core::voicepack::pins(&self.manifest)
    }

    /// Use the voice files in an added voice pack (already checked by `addons`).
    pub fn add_pack(&self, path: &Path) -> Result<bsr_core::voicepack::Header, String> {
        let mut f = std::io::BufReader::new(std::fs::File::open(path).map_err(|e| e.to_string())?);
        let (h, start) = bsr_core::voicepack::read_header(&mut f).map_err(|e| e.to_string())?;
        let mut added = self.added.lock().unwrap();
        for (name, off, len) in bsr_core::voicepack::layout(&h, start) {
            added.insert(name, (path.to_path_buf(), off, len));
        }
        Ok(h)
    }

    /// Write this app's voices for `lang` as voice packs (`.bsv`) in `dir`, one per voice, so they
    /// can be added to another copy of the app (Full International → Lite, "Slim down").
    /// Returns the files written; a language without voices here gives none.
    pub fn export_packs(&self, lang: &str, dir: &Path) -> Result<Vec<PathBuf>, String> {
        let vl = voice_lang(lang);
        let name = crate::speech::TEXT_LANGS.iter().find(|(c, _)| *c == vl).map_or(vl, |(_, n)| *n);
        let mut packs: Vec<(String, String, Vec<String>)> = Vec::new(); // (file, title, files)
        let s = |v: &Value| v.as_str().unwrap_or_default().to_string();
        if vl == "en" {
            let en = &self.manifest["english"];
            if self.has_files(&[&en["model"], &en["voices"]]) {
                packs.push(("voice-en.bsv".into(), "English voices".into(), vec![s(&en["model"]), s(&en["voices"])]));
            }
        } else if vl == "zh" {
            let zh = &self.manifest["mandarin"];
            if self.has_files(&[&zh["model"], &zh["voices"], &zh["g2p"]]) {
                packs.push(("voice-zh.bsv".into(), "Mandarin voices".into(), vec![s(&zh["model"]), s(&zh["voices"]), s(&zh["g2p"])]));
            }
        } else {
            for p in self.manifest["piper"].as_array().into_iter().flatten() {
                if p["lang"] == vl && self.has_files(&[&p["model"], &p["config"]]) {
                    let id = s(&p["id"]);
                    packs.push((format!("voice-{vl}-{id}.bsv"), format!("{name} voice ({id})"), vec![s(&p["model"]), s(&p["config"])]));
                }
            }
        }
        let pins = self.pins();
        let mut out = Vec::new();
        for (file, title, names) in packs {
            let data = names.iter().map(|n| self.read_file(n)).collect::<Result<Vec<_>, _>>()?;
            let refs: Vec<(&str, &[u8])> = names.iter().map(String::as_str).zip(data.iter().map(Vec::as_slice)).collect();
            let path = dir.join(&file);
            let mut f = std::io::BufWriter::new(std::fs::File::create(&path).map_err(|e| e.to_string())?);
            bsr_core::voicepack::write(&mut f, &title, vl, &refs, &pins).map_err(|e| e.to_string())?;
            std::io::Write::flush(&mut f).map_err(|e| e.to_string())?;
            out.push(path);
        }
        Ok(out)
    }

    /// Stop using a voice pack's files (it's being removed). A file other packs also have (the
    /// English and Mandarin packs both carry the Kokoro model) is then taken from one of them.
    pub fn remove_pack(&self, path: &Path) {
        let others: Vec<PathBuf> = {
            let mut added = self.added.lock().unwrap();
            let mut others: Vec<PathBuf> = added.values().map(|(p, _, _)| p.clone()).filter(|p| p != path).collect();
            others.sort();
            others.dedup();
            added.retain(|_, (p, _, _)| p != path);
            others
        };
        for p in others {
            if let Ok(mut f) = std::fs::File::open(&p).map(std::io::BufReader::new) {
                if let Ok((h, start)) = bsr_core::voicepack::read_header(&mut f) {
                    let mut added = self.added.lock().unwrap();
                    for (name, off, len) in bsr_core::voicepack::layout(&h, start) {
                        added.entry(name).or_insert((p.clone(), off, len));
                    }
                }
            }
        }
        *self.kokoro_model.lock().unwrap() = None;
        *self.kokoro.lock().unwrap() = None;
        *self.mandarin.lock().unwrap() = None;
        self.piper.lock().unwrap().clear();
    }

    fn read_file(&self, name: &str) -> Result<Vec<u8>, String> {
        let added = self.added.lock().unwrap().get(name).cloned();
        match added {
            Some((path, off, len)) => read_range(&path, off, len).map_err(|e| format!("Couldn't read the voice file {name}: {e}")),
            None => self.source()?.read(name),
        }
    }

    /// The starting voice per translation and per language: `{bsb: id, en: id, he: id, …}`.
    pub fn defaults(&self) -> Value {
        self.manifest["defaults"].clone()
    }

    pub fn credits(&self) -> Value {
        self.manifest["credits"].clone()
    }

    /// What `voice` means for `lang` (an unknown or empty id gets the language's default).
    fn engine(&self, voice: &str, lang: &str) -> Result<Engine, String> {
        let vl = voice_lang(lang);
        let id = voice.strip_prefix(OLD_PREFIX).unwrap_or(voice);
        let have = self.list(lang);
        let has = |id: &str| have.iter().any(|v| v["id"] == id);
        // An unknown voice gets the language's default, or else the first voice the app has.
        let id = if has(id) { id.to_string() } else {
            match self.manifest["defaults"][vl].as_str().filter(|d| has(d)) {
                Some(d) => d.to_string(),
                None => have.first().and_then(|v| v["id"].as_str()).ok_or("There's no voice for this language yet.")?.to_string(),
            }
        };
        let piper = self.manifest["piper"].as_array().into_iter().flatten().find(|p| p["id"] == id.as_str());
        if vl == "en" && piper.is_none() {
            let p = self.manifest["english"]["presets"].as_array().into_iter().flatten().find(|p| p["id"] == id.as_str()).ok_or("Unknown voice.")?;
            let num = |k: &str| p[k].as_f64().unwrap_or(1.0) as f32;
            let recipe = p["recipe"].as_str().unwrap_or_default().to_string();
            let british = recipe.trim_start().starts_with('b');
            return Ok(Engine::Kokoro { recipe, pitch: num("pitch"), speed: num("speed"), british });
        }
        if vl == "zh" {
            let p = self.manifest["mandarin"]["presets"].as_array().into_iter().flatten().find(|p| p["id"] == id.as_str()).ok_or("Unknown voice.")?;
            let recipe = p["recipe"].as_str().unwrap_or_default().to_string();
            return Ok(Engine::Mandarin { recipe, speed: p["speed"].as_f64().unwrap_or(1.0) as f32 });
        }
        let p = self.manifest["piper"].as_array().into_iter().flatten().find(|p| p["id"] == id.as_str()).ok_or("Unknown voice.")?;
        Ok(Engine::Piper { id, length_scale: p["lengthScale"].as_f64().unwrap_or(1.0) as f32 })
    }

    fn source(&self) -> Result<Arc<Source>, String> {
        self.source.lock().unwrap().clone().ok_or_else(|| "The voices are still starting; try again in a moment.".into())
    }

    fn threads() -> usize {
        // Leave a core free for the sound output and the UI.
        std::thread::available_parallelism().map_or(2, |n| n.get()).saturating_sub(1).clamp(1, 4)
    }

    /// Try each ONNX Runtime library in turn.
    fn with_runtime<T>(&self, load: impl Fn(&Path) -> Result<T, bsr_kokoro::Error>) -> Result<T, String> {
        let mut last = String::from("The voice engine (ONNX Runtime) wasn't found.");
        for rt in &self.runtimes {
            match load(rt) {
                Ok(t) => return Ok(t),
                Err(e) => last = format!("Couldn't start the voices: {e}"),
            }
        }
        Err(last)
    }

    /// The Kokoro model (once; a second or two). Blocking.
    fn load_kokoro_model(&self, name: &str) -> Result<Arc<bsr_kokoro::Model>, String> {
        if let Some(m) = self.kokoro_model.lock().unwrap().as_ref() {
            return Ok(m.clone());
        }
        let bytes = self.read_file(name)?;
        let model = Arc::new(self.with_runtime(|rt| bsr_kokoro::Model::load_bytes(rt, &bytes, Self::threads()))?);
        *self.kokoro_model.lock().unwrap() = Some(model.clone());
        Ok(model)
    }

    /// Load the English voices (once). Blocking.
    fn load_kokoro(&self) -> Result<Arc<KokoroLoaded>, String> {
        if let Some(l) = self.kokoro.lock().unwrap().as_ref() {
            return Ok(l.clone());
        }
        bsr_espeak::init(&self.espeak_dir).map_err(|e| e.to_string())?;
        let en = &self.manifest["english"];
        let model = self.load_kokoro_model(en["model"].as_str().unwrap_or_default())?;
        let voices = bsr_kokoro::Voices::parse(&self.read_file(en["voices"].as_str().unwrap_or_default())?).map_err(|e| e.to_string())?;
        let l = Arc::new(KokoroLoaded { model, voices });
        *self.kokoro.lock().unwrap() = Some(l.clone());
        Ok(l)
    }

    /// Load the Mandarin voices and pronunciation data (once). Blocking.
    fn load_mandarin(&self) -> Result<Arc<MandarinLoaded>, String> {
        if let Some(l) = self.mandarin.lock().unwrap().as_ref() {
            return Ok(l.clone());
        }
        let zh = &self.manifest["mandarin"];
        let name = |k: &str| zh[k].as_str().unwrap_or_default().to_string();
        let model = self.load_kokoro_model(&name("model"))?;
        let voices = bsr_kokoro::Voices::parse(&self.read_file(&name("voices"))?).map_err(|e| e.to_string())?;
        let data = bsr_kokoro::zh::Zh::parse(&self.read_file(&name("g2p"))?).map_err(|e| e.to_string())?;
        let l = Arc::new(MandarinLoaded { model, voices, zh: data });
        *self.mandarin.lock().unwrap() = Some(l.clone());
        Ok(l)
    }

    /// Load a Piper voice (once). Blocking.
    fn load_piper(&self, id: &str) -> Result<Arc<bsr_kokoro::piper::Voice>, String> {
        if let Some(v) = self.piper.lock().unwrap().get(id) {
            return Ok(v.clone());
        }
        bsr_espeak::init(&self.espeak_dir).map_err(|e| e.to_string())?;
        let p = self.manifest["piper"].as_array().into_iter().flatten().find(|p| p["id"] == id).ok_or("Unknown voice.")?;
        let mut config = bsr_kokoro::piper::Config::parse(&self.read_file(p["config"].as_str().unwrap_or_default())?).map_err(|e| e.to_string())?;
        config.speaker = p["speaker"].as_i64().unwrap_or(0);
        let bytes = self.read_file(p["model"].as_str().unwrap_or_default())?;
        let voice = Arc::new(self.with_runtime(|rt| bsr_kokoro::piper::Voice::load_bytes(rt, &bytes, config.clone(), Self::threads()))?);
        self.piper.lock().unwrap().insert(id.to_string(), voice.clone());
        Ok(voice)
    }

    /// Read one verse aloud. `on_words` is called as each piece starts, with its words' times
    /// from then. `next` (the following verses, in order) is made ahead, up to [`AHEAD_SECS`].
    pub async fn speak(
        self: &Arc<Self>,
        id: u64,
        text: &str,
        lang: &str,
        style: &Style,
        next: Vec<String>,
        on_words: impl Fn(Vec<(u32, u32)>) + Send + Sync + 'static,
    ) -> Result<(), String> {
        let engine = self.engine(&style.voice, lang)?;
        let vl = voice_lang(lang).to_string();
        let cancel = Arc::new(AtomicBool::new(false));
        if let Some(prev) = self.current.lock().unwrap().replace(Current { id, cancel: cancel.clone() }) {
            prev.cancel.store(true, Ordering::Relaxed);
        }
        // The last verse's worker stops making pieces ahead (after the one it's on, which this
        // verse may be waiting for).
        let more = Arc::new(AtomicBool::new(true));
        if let Some(prev) = self.making_ahead.lock().unwrap().replace(more.clone()) {
            prev.store(false, Ordering::Relaxed);
        }
        let (me, text, c) = (self.clone(), text.to_string(), cancel.clone());
        let (rate, user_pitch) = (style.rate as f32, style.pitch as f32);
        let result = tokio::task::spawn_blocking(move || -> Result<(), String> {
            let loading = me.loading.lock().unwrap_or_else(|e| e.into_inner());
            // How to make one piece's sound, and the pieces of a verse.
            let (make, pieces_of): (Box<dyn Fn(&Piece) -> Result<Spoken, String> + Send + Sync>, Box<dyn Fn(&str) -> Result<Vec<Piece>, String> + Send + Sync>) = match &engine {
                Engine::Kokoro { recipe, pitch, speed, british } => {
                    let loaded = me.load_kokoro()?;
                    let style = loaded.voices.blend(recipe).map_err(|e| e.to_string())?;
                    let pitch = (pitch * user_pitch).clamp(0.8, 1.25);
                    // A higher pitch is played faster, so make it slower to keep the pace.
                    let speed = (rate * speed / pitch).clamp(0.5, 2.0);
                    let british = *british;
                    let pace = me.english_pace.clone();
                    (
                        Box::new(move |p: &Piece| {
                            let t = std::time::Instant::now();
                            let ph = bsr_kokoro::phonemize(&p.say, british).map_err(|e| e.to_string())?;
                            let audio = loaded.model.synth(&bsr_kokoro::tokenize(&ph), &style, speed).map_err(|e| e.to_string())?;
                            let spoken = finish(&audio, bsr_kokoro::SAMPLE_RATE, pitch, &p.words);
                            let mut pace = pace.lock().unwrap();
                            pace.0 += spoken.secs();
                            pace.1 += t.elapsed().as_secs_f32();
                            Ok(spoken)
                        }),
                        Box::new(|t: &str| Ok(english_pieces(t))),
                    )
                }
                Engine::Mandarin { recipe, speed } => {
                    let loaded = me.load_mandarin()?;
                    let style = loaded.voices.blend(recipe).map_err(|e| e.to_string())?;
                    let pitch = user_pitch.clamp(0.8, 1.25);
                    let speed = (rate * speed / pitch).clamp(0.5, 2.0);
                    let l2 = loaded.clone();
                    (
                        Box::new(move |p: &Piece| {
                            let audio = loaded.model.synth(&bsr_kokoro::tokenize(&p.say), &style, speed).map_err(|e| e.to_string())?;
                            Ok(finish(&audio, bsr_kokoro::SAMPLE_RATE, pitch, &p.words))
                        }),
                        Box::new(move |t: &str| Ok(mandarin_pieces(t, &l2.zh))),
                    )
                }
                Engine::Piper { id, length_scale } => {
                    let voice = me.load_piper(id)?;
                    let pitch = user_pitch.clamp(0.8, 1.25);
                    let ls = (length_scale * pitch / rate).clamp(0.3, 4.0);
                    let vl = vl.clone();
                    (
                        Box::new(move |p: &Piece| {
                            let audio = voice.synth(&p.say, ls).map_err(|e| e.to_string())?;
                            Ok(finish(&audio, voice.config.sample_rate, pitch, &p.words))
                        }),
                        Box::new(move |t: &str| match vl.as_str() {
                            "he" => Ok(hebrew_pieces(t)),
                            "grc" => greek_pieces(t),
                            other => espeak_pieces(t, other),
                        }),
                    )
                }
            };
            drop(loading);
            let key = format!("{engine:?}|{rate}|{user_pitch}|");
            let mut pieces = pieces_of(&text)?;
            // English with nothing made ahead (▶, or a jump): start with a short piece.
            if matches!(engine, Engine::Kokoro { .. }) {
                let k = pieces.first().map(|p| format!("{key}{}", p.say)).unwrap_or_default();
                let a = me.ahead.0.lock().unwrap();
                if !a.ready.contains_key(&k) && !a.making.contains(&k) {
                    pieces = english_pieces_quick_start(&text);
                }
            }
            let mut following = Vec::new();
            for t in &next {
                following.extend(pieces_of(t)?);
            }
            // Keep only what this verse and the following ones need (another place, or other
            // settings, make the rest useless).
            {
                let keep: std::collections::HashSet<String> = pieces.iter().chain(&following).map(|p| format!("{key}{}", p.say)).collect();
                me.ahead.0.lock().unwrap().ready.retain(|k, _| keep.contains(k));
            }
            let (tx, rx) = std::sync::mpsc::channel::<audio::Chunk>();
            let on_words = Arc::new(on_words);
            let (c2, me2) = (c.clone(), me.clone());
            // This verse's result comes back as soon as its pieces are made; the worker then goes
            // on making the following verses' pieces, unwaited.
            let (made_tx, made_rx) = std::sync::mpsc::channel::<Result<(), String>>();
            std::thread::spawn(move || {
                let current = (|| -> Result<(), String> {
                for piece in &pieces {
                    if c2.load(Ordering::Relaxed) {
                        return Ok(());
                    }
                    let k = format!("{key}{}", piece.say);
                    let spoken = match ready_or_wait(&me2.ahead, &k) {
                        Some(s) => s,
                        None => make(piece)?,
                    };
                    let f = on_words.clone();
                    #[allow(unused_mut)]
                    let mut times = spoken.words.clone();
                    // The self-test plays silently at four times real speed (below).
                    #[cfg(debug_assertions)]
                    if std::env::var_os("BSR_SELFTEST").is_some() {
                        times.iter_mut().for_each(|t| t.0 /= 4);
                    }
                    let mut samples = spoken.samples;
                    samples.extend(std::iter::repeat_n(0.0, (spoken.rate as f32 * piece.pause) as usize));
                    let chunk = audio::Chunk { samples, rate: spoken.rate, on_start: Some(Box::new(move || f(times))) };
                    if tx.send(chunk).is_err() {
                        return Ok(());
                    }
                }
                Ok(())
                })();
                drop(tx);
                let _ = made_tx.send(current);
                // Make the following verses' pieces while this one plays, until there's enough
                // ready, or the next verse (or a stop) takes over.
                let mut secs = 0.0;
                for p in &following {
                    if secs >= AHEAD_SECS || !more.load(Ordering::Relaxed) {
                        break;
                    }
                    let k = format!("{key}{}", p.say);
                    let (lock, cv) = &*me2.ahead;
                    {
                        let mut a = lock.lock().unwrap();
                        if let Some(sp) = a.ready.get(&k) {
                            secs += sp.secs();
                            continue;
                        }
                        a.making.insert(k.clone());
                    }
                    let made = make(p);
                    let mut a = lock.lock().unwrap();
                    a.making.remove(&k);
                    if let Ok(sp) = made {
                        secs += sp.secs();
                        a.ready.insert(k, sp);
                    }
                    cv.notify_all();
                }
            });
            let made = move || made_rx.recv().unwrap_or_else(|_| Err("The voice stopped unexpectedly.".into()));
            #[cfg(debug_assertions)]
            if std::env::var_os("BSR_SELFTEST").is_some() {
                // Silent in the self-test, at four times real speed, so the page's word
                // highlighting can be checked (in quarter time, like the real playback).
                for chunk in rx {
                    if let Some(f) = chunk.on_start {
                        f();
                    }
                    let quarter = std::time::Duration::from_secs_f32(chunk.samples.len() as f32 / chunk.rate.max(1) as f32 / 4.0);
                    let end = std::time::Instant::now() + quarter;
                    while std::time::Instant::now() < end && !c.load(Ordering::Relaxed) {
                        std::thread::sleep(std::time::Duration::from_millis(10));
                    }
                }
                return made();
            }
            let played = me.output.play(rx, &c);
            c.store(true, Ordering::Relaxed);
            made().and(played)
        })
        .await
        .map_err(|e| e.to_string())?;
        let mut cur = self.current.lock().unwrap();
        if cur.as_ref().is_some_and(|c| c.id == id) {
            *cur = None;
        }
        result
    }

    /// Load a language's voice in the background and run it once, so the first verse read
    /// aloud starts sooner. Does nothing if it's already loaded.
    pub async fn warm(self: &Arc<Self>, lang: &str, voice: &str) -> Result<(), String> {
        let engine = self.engine(voice, lang)?;
        let me = self.clone();
        tokio::task::spawn_blocking(move || -> Result<(), String> {
            let fresh = {
                let _loading = me.loading.lock().unwrap_or_else(|e| e.into_inner());
                match &engine {
                    Engine::Kokoro { .. } => me.kokoro.lock().unwrap().is_none() && me.load_kokoro().is_ok(),
                    Engine::Mandarin { .. } => me.mandarin.lock().unwrap().is_none() && me.load_mandarin().is_ok(),
                    Engine::Piper { id, .. } => !me.piper.lock().unwrap().contains_key(id) && me.load_piper(id).is_ok(),
                }
            };
            // The first run of a model is the slowest: do it now, on a single word.
            if fresh {
                match &engine {
                    Engine::Kokoro { recipe, british, .. } => {
                        let l = me.load_kokoro()?;
                        let st = l.voices.blend(recipe).map_err(|e| e.to_string())?;
                        let ph = bsr_kokoro::phonemize("Amen.", *british).map_err(|e| e.to_string())?;
                        l.model.synth(&bsr_kokoro::tokenize(&ph), &st, 1.0).map_err(|e| e.to_string())?;
                    }
                    Engine::Piper { id, .. } => {
                        let _ = me.load_piper(id)?.synth("amen", 1.0);
                    }
                    Engine::Mandarin { .. } => {}
                }
            }
            Ok(())
        })
        .await
        .map_err(|e| e.to_string())?
    }

    /// True when `voice` is a natural English voice and this device makes it too slowly to
    /// keep up (the app then offers the fast English voice).
    pub fn too_slow(&self, voice: &str, lang: &str) -> bool {
        let (sound, spent) = *self.english_pace.lock().unwrap();
        matches!(self.engine(voice, lang), Ok(Engine::Kokoro { .. })) && slow_pace(sound, spent)
    }

    /// Stop the verse being read if it was started at or before `up_to`.
    pub fn stop(&self, up_to: u64) {
        let mut cur = self.current.lock().unwrap();
        if cur.as_ref().is_some_and(|c| c.id <= up_to) {
            cur.take().unwrap().cancel.store(true, Ordering::Relaxed);
        }
    }
}

/// Too slow: enough speech made to judge, and less sound made than the time it took.
fn slow_pace(sound: f32, spent: f32) -> bool {
    sound >= SLOW_AFTER_SECS && sound < SLOW_PACE * spent
}

#[cfg(test)]
mod pace_tests {
    use super::slow_pace;

    #[test]
    fn too_slow_only_after_enough_speech_and_below_real_time() {
        assert!(!slow_pace(10.0, 20.0), "too little speech to judge");
        assert!(slow_pace(30.0, 45.0), "0.67x real time (this PC's natural voice)");
        assert!(!slow_pace(30.0, 31.0), "about real time: the look-ahead covers it");
        assert!(!slow_pace(30.0, 3.0), "fast");
    }
}

/// A piece made ahead, or (if one is being made now) once it's ready; else None.
fn ready_or_wait(ahead: &(Mutex<Ahead>, Condvar), key: &str) -> Option<Spoken> {
    let (lock, cv) = ahead;
    let mut a = lock.lock().unwrap();
    loop {
        if let Some(s) = a.ready.remove(key) {
            return Some(s);
        }
        if !a.making.contains(key) {
            return None;
        }
        a = cv.wait(a).unwrap();
    }
}

/// Trimmed audio with its playback rate (raised with the pitch) and word start times.
fn finish(audio: &[f32], sample_rate: u32, pitch: f32, words: &[(u32, u32)]) -> Spoken {
    let samples = bsr_kokoro::trim(audio).to_vec();
    let rate = (sample_rate as f32 * pitch).round() as u32;
    let ms = (samples.len() as u64 * 1000 / rate.max(1) as u64) as u32;
    Spoken { samples, rate, words: word_times(ms, words) }
}

/// Where to look for the ONNX Runtime library, in order.
pub fn runtime_candidates(resources: Option<&Path>) -> Vec<PathBuf> {
    if cfg!(target_os = "android") {
        return vec![PathBuf::from("libonnxruntime.so")];
    }
    let lib = if cfg!(windows) {
        "onnxruntime.dll"
    } else if cfg!(target_os = "macos") {
        "libonnxruntime.dylib"
    } else {
        "libonnxruntime.so"
    };
    let mut v = Vec::new();
    if let Some(p) = std::env::var_os("BSR_ORT_LIB") {
        v.push(PathBuf::from(p));
    }
    if let Some(r) = resources {
        v.push(r.join("onnxruntime").join(lib));
    }
    if let Some(exe) = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)) {
        v.push(exe.join(lib));
    }
    if cfg!(target_os = "linux") {
        v.push(PathBuf::from("libonnxruntime.so.1"));
    }
    v.push(PathBuf::from(lib));
    v
}

/// The voice files on desktop: the app's resources, or (development) the bundle in the source
/// tree. `BSR_VOICES_DIR` overrides both in debug builds.
pub fn desktop_source(resources: Option<&Path>) -> Option<Source> {
    #[cfg(debug_assertions)]
    if let Some(d) = std::env::var_os("BSR_VOICES_DIR") {
        return Some(Source::Dir(PathBuf::from(d)));
    }
    let mut dirs: Vec<PathBuf> = resources.map(|r| r.join("voices")).into_iter().collect();
    if cfg!(debug_assertions) {
        dirs.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("voices-bundle").join("voices"));
    }
    dirs.into_iter().find(|d| d.join("kokoro.onnx").is_file()).map(Source::Dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The voice list with stand-in files: the built-in voices (as in the full app), or none.
    fn voices() -> Voices {
        let dir = std::env::temp_dir().join(format!("bsr-voices-list-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for n in ["kokoro.onnx", "kokoro.kvx", "he_IL-saspeech-medium.onnx", "he_IL-saspeech-medium.onnx.json", "el_GR-joy-medium.onnx", "el_GR-joy-medium.onnx.json"] {
            std::fs::write(dir.join(n), b"").unwrap();
        }
        Voices::new(std::env::temp_dir(), vec![], Some(Source::Dir(dir)))
    }

    #[test]
    fn the_fast_english_voice_comes_after_the_natural_ones() {
        let dir = std::env::temp_dir().join(format!("bsr-voices-fast-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for n in ["kokoro.onnx", "kokoro.kvx", "en_US-joe-medium.onnx", "en_US-joe-medium.onnx.json"] {
            std::fs::write(dir.join(n), b"").unwrap();
        }
        let v = Voices::new(std::env::temp_dir(), vec![], Some(Source::Dir(dir)));
        let en = v.list("en");
        assert_eq!(en.len(), 22);
        assert_eq!(en[21]["id"], "fast-male-american-1");
        assert_eq!(v.engine("fast-male-american-1", "en").unwrap(), Engine::Piper { id: "fast-male-american-1".into(), length_scale: 1.0 });
        assert!(matches!(v.engine("", "en").unwrap(), Engine::Kokoro { .. }), "the natural voice stays the default");
    }

    #[test]
    fn lists_defaults_and_choices() {
        let v = voices();
        let en = v.list("en");
        assert_eq!(en.len(), 21);
        assert_eq!(en[0], json!({"id": "male-american-1", "name": "male-american-1"}));
        assert_eq!(v.list("he"), [json!({"id": "male-hebrew-1", "name": "male-hebrew-1"})]);
        assert_eq!(v.list("hbo"), v.list("he"));
        assert_eq!(v.list("grc"), [json!({"id": "female-greek-1", "name": "female-greek-1"})]);
        assert!(v.list("de").is_empty() && !v.speaks("de") && v.speaks("en"));
        assert_eq!(v.defaults()["kjv"], "male-british-1");
        // Ids from 0.3.1 ("kokoro:…") still work; unknown or empty ids get the language's default.
        assert_eq!(v.engine("kokoro:male-british-1", "en").unwrap(), Engine::Kokoro { recipe: "bm_george:50,bm_lewis:50".into(), pitch: 1.0, speed: 1.0, british: true });
        assert_eq!(v.engine("", "en"), v.engine("male-american-1", "en"));
        assert_eq!(v.engine("nobody", "he").unwrap(), Engine::Piper { id: "male-hebrew-1".into(), length_scale: 2.0 });
        assert_eq!(v.engine("male-hebrew-1", "grc").unwrap(), Engine::Piper { id: "female-greek-1".into(), length_scale: 1.0 });
        assert!(v.engine("", "de").is_err());
        // The international voices come as voice packs.
        assert!(!v.speaks("ar") && !v.speaks("fa"));
        assert!(Voices::new(std::env::temp_dir(), vec![], None).source().unwrap_err().contains("starting"));
    }

    #[test]
    fn voice_packs_add_and_remove_voices() {
        // The Lite app: no voices inside.
        let v = Voices::new(std::env::temp_dir(), vec![], Some(Source::Apk { apk: PathBuf::from("x.apk"), files: HashMap::new() }));
        assert!(!v.speaks("en") && !v.speaks("fa"));
        let dir = std::env::temp_dir().join(format!("bsr-voices-pack-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // A pack with the second Persian voice's two file names (stand-in bytes: add_pack only
        // reads the layout; addons checks the checksums before a pack gets this far).
        let header = json!({"format":"bsv1","title":"Persian voice","lang":"fa","files":[
            {"name":"fa_IR-reza_ibrahim-medium.onnx","size":5,"sha256":"0".repeat(64)},
            {"name":"fa_IR-reza_ibrahim-medium.onnx.json","size":2,"sha256":"0".repeat(64)}]}).to_string();
        let mut bytes = b"BSV1".to_vec();
        bytes.extend((header.len() as u32).to_le_bytes());
        bytes.extend(header.as_bytes());
        bytes.extend(b"MODEL{}");
        let pack = dir.join("fa.bsv");
        std::fs::write(&pack, &bytes).unwrap();
        v.add_pack(&pack).unwrap();
        assert_eq!(v.list("fa"), [json!({"id": "male-persian-2", "name": "male-persian-2"})]);
        // The default Persian voice isn't here, so the one that is gets used.
        assert_eq!(v.engine("", "fa").unwrap(), Engine::Piper { id: "male-persian-2".into(), length_scale: 1.0 });
        assert_eq!(v.read_file("fa_IR-reza_ibrahim-medium.onnx.json").unwrap(), b"{}");
        assert_eq!(v.read_file("fa_IR-reza_ibrahim-medium.onnx").unwrap(), b"MODEL");
        v.remove_pack(&pack);
        assert!(!v.speaks("fa"));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn pieces_keep_verse_word_numbers() {
        let p = english_pieces("Jesus wept. Then — he spoke!");
        assert_eq!(p.len(), 2);
        assert_eq!(p[0].words.iter().map(|w| w.1).collect::<Vec<_>>(), [0, 1]);
        assert_eq!(p[1].words.iter().map(|w| w.1).collect::<Vec<_>>(), [2, 3, 4]); // "—" isn't a word
        let h = hebrew_pieces("מִזְמֹ֥ור לְדָוִ֑ד יְהוָ֥ה רֹ֝עִ֗י לֹ֣א אֶחְסָֽר׃");
        assert_eq!(h.len(), 2);
        assert_eq!(h[1].words.last().unwrap().1, 5);
    }

    #[test]
    fn greek_spelling_for_the_voice() {
        assert_eq!(greek_for_piper("πάντα δι’ αὐτοῦ ἐγένετο"), "πάντα δι αυτού εγένετο");
        assert_eq!(greek_for_piper("ὃ γέγονεν"), "ο γέγονεν");
        bsr_espeak::init(&std::env::temp_dir().join(format!("bsr-voices-test-{}", std::process::id()))).unwrap();
        let p = greek_pieces("Ἐν ἀρχῇ ἦν ὁ λόγος, καὶ ὁ λόγος ἦν πρὸς τὸν θεόν. οὗτος ἦν ἐν ἀρχῇ πρὸς τὸν θεόν.").unwrap();
        assert_eq!(p.len(), 2);
        assert_eq!(p[0].words.len(), 12);
        assert_eq!(p[1].words.first().unwrap().1, 12);
        assert!(p[0].say.contains("lˈoɣos"), "{}", p[0].say);
    }

    #[test]
    fn files_are_read_from_a_folder_or_in_place_from_an_archive() {
        let dir = std::env::temp_dir().join(format!("bsr-voices-src-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.onnx"), b"model").unwrap();
        std::fs::write(dir.join("pack.apk"), b"....HELLO....").unwrap();
        assert_eq!(Source::Dir(dir.clone()).read("a.onnx").unwrap(), b"model");
        assert!(Source::Dir(dir.clone()).read("../a.onnx").is_err());
        let apk = Source::Apk { apk: dir.join("pack.apk"), files: HashMap::from([("h".to_string(), (4, 5))]) };
        assert_eq!(apk.read("h").unwrap(), b"HELLO");
        assert!(apk.read("x").is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    /// The whole speak path, silently (BSR_SELFTEST=1): English, then Hebrew, then Greek.
    #[test]
    #[ignore]
    fn speak_path_in_every_language() {
        let v = Arc::new(Voices::new(std::env::temp_dir().join("bsr-voices-real"), runtime_candidates(None), desktop_source(None)));
        for (lang, text, next) in [
            ("en", "The LORD is my shepherd; I shall not want.", "He maketh me to lie down in green pastures."),
            ("he", "מִזְמֹ֥ור לְדָוִ֑ד יְהוָ֥ה רֹ֝עִ֗י לֹ֣א אֶחְסָֽר׃", "בִּנְאֹ֣ות דֶּ֭שֶׁא יַרְבִּיצֵ֑נִי"),
            ("grc", "Ἐν ἀρχῇ ἦν ὁ λόγος.", "οὗτος ἦν ἐν ἀρχῇ."),
        ] {
            let t = std::time::Instant::now();
            let words = Arc::new(Mutex::new(0usize));
            let w2 = words.clone();
            tauri::async_runtime::block_on(v.speak(1, text, lang, &Style::default(), vec![next.into()], move |ws| *w2.lock().unwrap() += ws.len())).unwrap();
            eprintln!("{lang}: {} words timed in {:?}", words.lock().unwrap(), t.elapsed());
        }
    }

    /// Psalm 23:1–2 in Hebrew with the real voice, piece by piece, timed.
    #[test]
    #[ignore]
    fn hebrew_psalm_23_with_the_real_voice() {
        let v = Voices::new(std::env::temp_dir().join("bsr-voices-real"), runtime_candidates(None), desktop_source(None));
        let voice = v.load_piper("male-hebrew-1").unwrap();
        for text in ["מִזְמֹ֥ור לְדָוִ֑ד יְהוָ֥ה רֹ֝עִ֗י לֹ֣א אֶחְסָֽר׃", "בִּנְאֹ֣ות דֶּ֭שֶׁא יַרְבִּיצֵ֑נִי עַל־מֵ֖י מְנֻחֹ֣ות יְנַהֲלֵֽנִי׃"] {
            for p in hebrew_pieces(text) {
                let t = std::time::Instant::now();
                let audio = voice.synth(&p.say, 1.5).unwrap();
                eprintln!("{:?}: {} samples in {:?}", p.say, audio.len(), t.elapsed());
            }
        }
    }

    /// Every WLC verse becomes Hebrew pieces quickly (BSR_WLC=data/wlc.json).
    #[test]
    #[ignore]
    fn every_hebrew_verse_converts() {
        let wlc: Value = serde_json::from_slice(&std::fs::read(std::env::var("BSR_WLC").unwrap()).unwrap()).unwrap();
        let t = std::time::Instant::now();
        let mut n = 0;
        for book in wlc["content"]["books"].as_array().unwrap() {
            for ch in book["chapters"].as_array().unwrap() {
                for v in ch.as_array().unwrap() {
                    let p = hebrew_pieces(v.as_str().unwrap());
                    assert!(!p.is_empty() || v.as_str().unwrap().trim().is_empty());
                    n += 1;
                }
            }
        }
        eprintln!("{n} verses in {:?}", t.elapsed());
    }

    /// Speaks with the real bundle (BSR_ORT_LIB=…/libonnxruntime.so, bundle in voices-bundle/).
    #[test]
    #[ignore]
    fn speaks_every_language_with_the_real_voices() {
        let src = desktop_source(None).expect("voices-bundle");
        let v = Voices::new(std::env::temp_dir().join("bsr-voices-real"), runtime_candidates(None), Some(src));
        for (lang, text) in [("en", "In the beginning was the Word."), ("he", "בְּרֵאשִׁ֖ית בָּרָ֣א אֱלֹהִ֑ים"), ("grc", "Ἐν ἀρχῇ ἦν ὁ λόγος.")] {
            let e = v.engine("", lang).unwrap();
            let pieces = match &e {
                Engine::Kokoro { .. } => english_pieces(text),
                Engine::Piper { .. } if lang == "he" => hebrew_pieces(text),
                Engine::Piper { .. } => greek_pieces(text).unwrap(),
                Engine::Mandarin { .. } => unreachable!("not in the English bundle"),
            };
            let audio = match &e {
                Engine::Kokoro { recipe, .. } => {
                    let l = v.load_kokoro().unwrap();
                    let st = l.voices.blend(recipe).unwrap();
                    let ph = bsr_kokoro::phonemize(&pieces[0].say, false).unwrap();
                    l.model.synth(&bsr_kokoro::tokenize(&ph), &st, 1.0).unwrap()
                }
                Engine::Piper { id, length_scale } => v.load_piper(id).unwrap().synth(&pieces[0].say, *length_scale).unwrap(),
                Engine::Mandarin { .. } => unreachable!("not in the English bundle"),
            };
            assert!(audio.len() > 10_000, "{lang}: {} samples", audio.len());
        }
    }

    #[test]
    fn removing_a_pack_keeps_files_another_pack_also_has() {
        let dir = std::env::temp_dir().join(format!("bsr-shared-packs-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let pins: HashMap<String, String> = [("kokoro.onnx", b"model".as_slice()), ("kokoro.kvx", b"en"), ("kokoro-zh.kvx", b"zh")]
            .iter().map(|(n, d)| (n.to_string(), bsr_core::voicepack::sha256_hex(d))).collect();
        let pack = |file: &str, lang: &str, files: &[(&str, &[u8])]| {
            let path = dir.join(file);
            let mut f = std::fs::File::create(&path).unwrap();
            bsr_core::voicepack::write(&mut f, file, lang, files, &pins).unwrap();
            path
        };
        let en = pack("en.bsv", "en", &[("kokoro.onnx", b"model"), ("kokoro.kvx", b"en")]);
        let zh = pack("zh.bsv", "zh", &[("kokoro.onnx", b"model"), ("kokoro-zh.kvx", b"zh")]);
        let v = Voices::new(dir.join("espeak"), vec![], None);
        v.add_pack(&en).unwrap();
        v.add_pack(&zh).unwrap();
        v.remove_pack(&zh);
        assert_eq!(v.read_file("kokoro.onnx").unwrap(), b"model");
        assert!(v.read_file("kokoro-zh.kvx").is_err());
        v.add_pack(&zh).unwrap();
        v.remove_pack(&en);
        assert_eq!(v.read_file("kokoro.onnx").unwrap(), b"model");
        assert!(v.read_file("kokoro.kvx").is_err());
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Mandarin from a voice pack (`BSR_ZH_PACK=…/voice-zh.bsv`): Genesis 1:1–2 in two pieces,
    /// each spoken. With `BSR_ZH_WAV=out.wav` the sound is saved, to listen to.
    #[test]
    #[ignore]
    fn speaks_mandarin_from_its_voice_pack() {
        let pack = std::env::var("BSR_ZH_PACK").expect("BSR_ZH_PACK=…/voice-zh.bsv");
        let v = Voices::new(std::env::temp_dir().join("bsr-voices-zh"), runtime_candidates(None), None);
        v.add_pack(Path::new(&pack)).unwrap();
        assert_eq!(v.list("zh").len(), 8);
        let Engine::Mandarin { recipe, speed } = v.engine("", "zh").unwrap() else { panic!("not Mandarin") };
        assert_eq!(recipe, "zf_xiaoxiao");
        let l = v.load_mandarin().unwrap();
        let text = "起初，神创造天地。地是空虚混沌，渊面黑暗；神的灵运行在水面上。";
        let pieces = mandarin_pieces(text, &l.zh);
        assert_eq!(pieces.len(), 3, "{pieces:?}");
        assert!(pieces[0].say.contains(','), "{}", pieces[0].say);
        let style = l.voices.blend(&recipe).unwrap();
        let mut all = Vec::new();
        for p in &pieces {
            let audio = l.model.synth(&bsr_kokoro::tokenize(&p.say), &style, speed).unwrap();
            assert!(audio.len() > 10_000, "{}: {} samples", p.say, audio.len());
            all.extend_from_slice(bsr_kokoro::trim(&audio));
            all.extend(std::iter::repeat_n(0.0, (bsr_kokoro::SAMPLE_RATE as f32 * p.pause) as usize));
        }
        if let Some(out) = std::env::var_os("BSR_ZH_WAV") {
            let rate = bsr_kokoro::SAMPLE_RATE;
            let data: Vec<u8> = all.iter().flat_map(|x| ((x.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()).collect();
            let mut wav = Vec::new();
            wav.extend_from_slice(b"RIFF");
            wav.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
            wav.extend_from_slice(b"WAVEfmt ");
            wav.extend_from_slice(&16u32.to_le_bytes());
            wav.extend_from_slice(&1u16.to_le_bytes());
            wav.extend_from_slice(&1u16.to_le_bytes());
            wav.extend_from_slice(&rate.to_le_bytes());
            wav.extend_from_slice(&(rate * 2).to_le_bytes());
            wav.extend_from_slice(&2u16.to_le_bytes());
            wav.extend_from_slice(&16u16.to_le_bytes());
            wav.extend_from_slice(b"data");
            wav.extend_from_slice(&(data.len() as u32).to_le_bytes());
            wav.extend_from_slice(&data);
            std::fs::write(out, wav).unwrap();
        }
    }

    /// Pace of the Hebrew and Greek voices at their manifest settings: seconds per syllable.
    #[test]
    #[ignore]
    fn hebrew_and_greek_pace() {
        use unicode_normalization::UnicodeNormalization;
        let src = desktop_source(None).expect("voices-bundle");
        let v = Voices::new(std::env::temp_dir().join("bsr-voices-real"), runtime_candidates(None), Some(src));
        let he = "מִזְמֹ֥ור לְדָוִ֑ד יְהוָ֥ה רֹ֝עִ֗י לֹ֣א אֶחְסָֽר׃ בִּנְאֹ֣ות דֶּ֭שֶׁא יַרְבִּיצֵ֑נִי עַל־מֵ֖י מְנֻחֹ֣ות יְנַהֲלֵֽנִי׃ נַפְשִׁ֥י יְשֹׁובֵ֑ב יַֽנְחֵ֥נִי בְמַעְגְּלֵי־צֶ֝֗דֶק לְמַ֣עַן שְׁמֹֽו׃";
        let grc = "Ἐν ἀρχῇ ἦν ὁ λόγος, καὶ ὁ λόγος ἦν πρὸς τὸν θεόν, καὶ θεὸς ἦν ὁ λόγος. οὗτος ἦν ἐν ἀρχῇ πρὸς τὸν θεόν. πάντα δι’ αὐτοῦ ἐγένετο, καὶ χωρὶς αὐτοῦ ἐγένετο οὐδὲ ἕν ὃ γέγονεν.";
        let vowels = |s: &str| s.nfd().filter(|c| "aeiouɛɔəɪʊyæɐ".contains(*c)).count();
        for (lang, text) in [("he", he), ("grc", grc)] {
            let Engine::Piper { id, length_scale } = v.engine("", lang).unwrap() else { panic!() };
            let voice = v.load_piper(&id).unwrap();
            let pieces = if lang == "he" { hebrew_pieces(text) } else { greek_pieces(text).unwrap() };
            let (mut secs, mut syl) = (0.0, 0);
            for p in &pieces {
                secs += voice.synth(&p.say, length_scale).unwrap().len() as f64 / voice.config.sample_rate as f64;
                syl += vowels(&p.say);
            }
            eprintln!("PACE {lang} ls={length_scale} {syl} syllables {secs:.1}s {:.3} s/syllable", secs / syl as f64);
        }
    }
}

#[cfg(test)]
mod measure {
    use super::*;

    /// How fast each voice makes speech here: seconds of sound per second of work (>1 = faster
    /// than it plays). BSR_ORT_LIB=…/libonnxruntime.so BSR_VOICES_DIR=…/voices `-- --ignored`
    #[test]
    #[ignore]
    fn speed_of_making_speech() {
        let v = Voices::new(std::env::temp_dir().join("bsr-voices-real"), runtime_candidates(None), Some(Source::Dir(std::env::var_os("BSR_VOICES_DIR").unwrap().into())));
        let en = "The LORD is my shepherd; I shall not want. He maketh me to lie down in green pastures: he leadeth me beside the still waters. He restoreth my soul: he leadeth me in the paths of righteousness for his name's sake. Yea, though I walk through the valley of the shadow of death, I will fear no evil: for thou art with me; thy rod and thy staff they comfort me.";
        let Engine::Kokoro { recipe, .. } = v.engine("", "en").unwrap() else { panic!() };
        let t = std::time::Instant::now();
        let l = v.load_kokoro().unwrap();
        eprintln!("load {:?} threads {}", t.elapsed(), Voices::threads());
        let st = l.voices.blend(&recipe).unwrap();
        let (mut work, mut sound) = (0.0, 0.0);
        for (i, p) in english_pieces(en).iter().enumerate() {
            let t = std::time::Instant::now();
            let ph = bsr_kokoro::phonemize(&p.say, false).unwrap();
            let a = l.model.synth(&bsr_kokoro::tokenize(&ph), &st, 1.0).unwrap();
            let (w, s) = (t.elapsed().as_secs_f64(), a.len() as f64 / bsr_kokoro::SAMPLE_RATE as f64);
            eprintln!("piece {i}: {} chars, {s:.2}s of sound in {w:.2}s", p.say.len());
            if i > 0 { work += w; sound += s; }
        }
        eprintln!("SPEED en {:.2}x real time", sound / work);
    }

    /// Psalm 23:1-4 from each English Piper voice in BSR_PIPER_EN_DIR, as WAV files there, with
    /// each voice's speed. BSR_ORT_LIB=… `-- --ignored`
    #[test]
    #[ignore]
    fn english_piper_samples() {
        let dir = PathBuf::from(std::env::var_os("BSR_PIPER_EN_DIR").unwrap());
        let v = Voices::new(std::env::temp_dir().join("bsr-voices-real"), runtime_candidates(None), None);
        bsr_espeak::init(&v.espeak_dir).unwrap();
        let text = "The LORD is my shepherd; I shall not want. He maketh me to lie down in green pastures: he leadeth me beside the still waters. He restoreth my soul: he leadeth me in the paths of righteousness for his name's sake. Yea, though I walk through the valley of the shadow of death, I will fear no evil: for thou art with me; thy rod and thy staff they comfort me.";
        let mut names: Vec<_> = std::fs::read_dir(&dir).unwrap().filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "onnx")).collect();
        names.sort();
        for model in names {
            let config = bsr_kokoro::piper::Config::parse(&std::fs::read(model.with_extension("onnx.json")).unwrap()).unwrap();
            let rate = config.sample_rate;
            let bytes = std::fs::read(&model).unwrap();
            let voice = v.with_runtime(|rt| bsr_kokoro::piper::Voice::load_bytes(rt, &bytes, config.clone(), Voices::threads())).unwrap();
            let (mut all, mut work) = (Vec::new(), 0.0);
            for p in espeak_pieces(text, "en").unwrap() {
                let t = std::time::Instant::now();
                let a = voice.synth(&p.say, 1.0).unwrap();
                work += t.elapsed().as_secs_f64();
                all.extend_from_slice(bsr_kokoro::trim(&a));
                all.extend(std::iter::repeat_n(0.0, (rate as f32 * p.pause) as usize));
            }
            let secs = all.len() as f64 / rate as f64;
            eprintln!("SAMPLE {}: {secs:.1}s of sound in {work:.1}s = {:.1}x real time", model.file_name().unwrap().to_string_lossy(), secs / work);
            let mut wav = Vec::new();
            let n = all.len() as u32 * 2;
            for (tag, x) in [(&b"RIFF"[..], 36 + n), (b"WAVEfmt ", 16)] {
                wav.extend_from_slice(tag);
                wav.extend_from_slice(&x.to_le_bytes());
            }
            wav.extend_from_slice(&1u16.to_le_bytes());
            wav.extend_from_slice(&1u16.to_le_bytes());
            wav.extend_from_slice(&rate.to_le_bytes());
            wav.extend_from_slice(&(rate * 2).to_le_bytes());
            wav.extend_from_slice(&2u16.to_le_bytes());
            wav.extend_from_slice(&16u16.to_le_bytes());
            wav.extend_from_slice(b"data");
            wav.extend_from_slice(&n.to_le_bytes());
            for s in all {
                wav.extend_from_slice(&((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
            }
            std::fs::write(model.with_extension("wav"), wav).unwrap();
        }
    }

    /// Listening to Psalm 23 as the reader does (each verse with the following ones ahead), on a
    /// silent device in real time: how long until the first word, and how long the listener
    /// waits in silence for the voice. BSR_NULL_AUDIO=1 BSR_ORT_LIB=… BSR_VOICES_DIR=… `-- --ignored`
    #[test]
    #[ignore]
    fn waits_while_listening() {
        let v = Arc::new(Voices::new(std::env::temp_dir().join("bsr-voices-real"), runtime_candidates(None), Some(Source::Dir(std::env::var_os("BSR_VOICES_DIR").unwrap().into()))));
        let verses = [
            "The LORD is my shepherd; I shall not want.",
            "He maketh me to lie down in green pastures: he leadeth me beside the still waters.",
            "He restoreth my soul: he leadeth me in the paths of righteousness for his name's sake.",
            "Yea, though I walk through the valley of the shadow of death, I will fear no evil: for thou art with me; thy rod and thy staff they comfort me.",
            "Thou preparest a table before me in the presence of mine enemies: thou anointest my head with oil; my cup runneth over.",
            "Surely goodness and mercy shall follow me all the days of my life: and I will dwell in the house of the LORD for ever.",
        ];
        let warm = std::env::var_os("BSR_WARM").is_some_and(|w| !w.is_empty());
        if warm {
            tauri::async_runtime::block_on(v.warm("en", "")).unwrap();
        }
        let t0 = std::time::Instant::now();
        let first = Arc::new(Mutex::new(None::<std::time::Duration>));
        for (i, text) in verses.iter().enumerate() {
            let f = first.clone();
            let ahead = verses[i + 1..].iter().map(|s| s.to_string()).collect();
            let t = std::time::Instant::now();
            let style = Style { voice: std::env::var("BSR_VOICE").unwrap_or_default(), ..Style::default() };
            tauri::async_runtime::block_on(v.speak(i as u64 + 1, text, "en", &style, ahead, move |_| {
                f.lock().unwrap().get_or_insert(t0.elapsed());
            }))
            .unwrap();
            eprintln!("verse {}: {:.1}s, waited so far {:.1}s", i + 1, t.elapsed().as_secs_f32(), v.output.waited());
        }
        let voice = std::env::var("BSR_VOICE").unwrap_or_default();
        eprintln!("TOO SLOW for this device: {}", v.too_slow(&voice, "en"));
        eprintln!("WAITS warm={warm}: first word after {:.1}s; silent waits after that {:.1}s; total {:.1}s", first.lock().unwrap().unwrap().as_secs_f32(), v.output.waited(), t0.elapsed().as_secs_f32());
    }
}
