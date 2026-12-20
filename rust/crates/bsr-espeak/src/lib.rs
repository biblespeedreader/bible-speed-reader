//! eSpeak NG built into the app (see `build.rs`): text (or eSpeak phonemes) in, 16-bit mono audio
//! and the time each word starts out. Nothing here plays sound or touches the network.
//!
//! eSpeak keeps global state and isn't thread-safe, so every call goes through one lock.

use std::ffi::{c_char, c_int, c_short, c_uint, c_void, CString};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

/// The eSpeak NG version built in.
pub const VERSION: &str = "1.52.0";

// ---------- the data files, built into the binary (about 1 MB) ----------

macro_rules! data {
    ($($path:literal),* $(,)?) => { &[$(($path, include_bytes!(concat!("../espeak-ng/data/", $path)) as &[u8])),*] };
}
/// English, Hebrew and Greek (modern and ancient); Arabic, Persian, French, Korean and 25 more
/// languages with voices (for the international Bibles: compiled from eSpeak NG 1.52's dictsource with examples/compile-dicts.rs);
/// plus the gentler voice variants offered.
const DATA: &[(&str, &[u8])] = data!(
    "phondata", "phonindex", "phontab", "intonations", "en_dict", "he_dict", "el_dict", "grc_dict",
    "ar_dict", "fa_dict", "fr_dict", "ko_dict",
    "es_dict", "ru_dict", "uk_dict", "cs_dict", "de_dict", "pl_dict", "sk_dict", "pt_dict", "vi_dict", "it_dict", "bn_dict", "ta_dict", "gu_dict", "kn_dict", "mr_dict", "te_dict", "ur_dict", "nl_dict", "ne_dict", "hu_dict", "da_dict", "sr_dict", "hi_dict", "tr_dict", "sw_dict",
    "lang/gmw/en", "lang/gmw/en-US", "lang/grk/el", "lang/grk/grc", "lang/sem/he",
    "lang/sem/ar", "lang/ira/fa", "lang/roa/fr", "lang/ko",
    "lang/zlw/sk", "lang/zlw/pl", "lang/zlw/cs", "lang/zls/sr", "lang/zle/uk", "lang/zle/ru", "lang/urj/hu", "lang/trk/tr", "lang/dra/te", "lang/dra/ta", "lang/dra/kn", "lang/bnt/sw", "lang/roa/pt-BR", "lang/roa/pt", "lang/roa/it", "lang/roa/es-419", "lang/roa/es", "lang/aav/vi", "lang/inc/ur", "lang/inc/ne", "lang/inc/mr", "lang/inc/hi", "lang/inc/gu", "lang/inc/bn", "lang/gmw/nl", "lang/gmw/de", "lang/gmq/da",
    "voices/!v/f2", "voices/!v/f4", "voices/!v/Annie", "voices/!v/linda", "voices/!v/steph",
    "voices/!v/m3", "voices/!v/m7", "voices/!v/Michael",
);

/// Voice variants included (eSpeak names).
pub const VARIANTS: &[&str] = &["f2", "f4", "Annie", "linda", "steph", "m3", "m7", "Michael"];
/// Languages included (eSpeak voice names).
pub const LANGUAGES: &[&str] = &[
    "en", "en-us", "he", "el", "grc", "ar", "fa", "fr", "ko",
    "es", "es-419", "ru", "uk", "cs", "de", "pl", "sk", "pt", "pt-br", "vi", "it", "bn", "ta", "gu", "kn", "mr", "te", "ur", "nl", "ne", "hu", "da", "sr", "hi", "tr", "sw",
];

/// Write the data files under `dir/espeak-ng-data` (only those missing or different).
pub fn unpack_data(dir: &Path) -> std::io::Result<PathBuf> {
    let base = dir.join("espeak-ng-data");
    for (rel, bytes) in DATA {
        let path = base.join(rel);
        if std::fs::read(&path).is_ok_and(|have| have == *bytes) {
            continue;
        }
        std::fs::create_dir_all(path.parent().unwrap())?;
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, bytes)?;
        std::fs::rename(&tmp, &path)?;
    }
    Ok(base)
}

// ---------- FFI (speak_lib.h) ----------

#[repr(C)]
struct Event {
    kind: c_int,
    unique_identifier: c_uint,
    text_position: c_int,
    length: c_int,
    audio_position: c_int,
    sample: c_int,
    user_data: *mut c_void,
    id: [u8; 8], // union { int number; const char *name; char string[8]; }
}
const EVENT_LIST_TERMINATED: c_int = 0;
const EVENT_WORD: c_int = 1;

type Callback = unsafe extern "C" fn(*mut c_short, c_int, *mut Event) -> c_int;

const AUDIO_OUTPUT_SYNCHRONOUS: c_int = 2;
const CHARS_UTF8: c_uint = 1;
const PHONEMES: c_uint = 0x100;
const POS_CHARACTER: c_int = 1;
const RATE: c_int = 1;
const PITCH: c_int = 3;
const RANGE: c_int = 4;

unsafe extern "C" {
    fn espeak_Initialize(output: c_int, buflength: c_int, path: *const c_char, options: c_int) -> c_int;
    fn espeak_SetSynthCallback(cb: Callback);
    fn espeak_SetVoiceByName(name: *const c_char) -> c_int;
    fn espeak_SetParameter(parameter: c_int, value: c_int, relative: c_int) -> c_int;
    fn espeak_Synth(
        text: *const c_void, size: usize, position: c_uint, position_type: c_int, end_position: c_uint,
        flags: c_uint, unique_identifier: *mut c_uint, user_data: *mut c_void,
    ) -> c_int;
    fn espeak_Synchronize() -> c_int;
    fn espeak_TextToPhonemes(textptr: *mut *const c_void, textmode: c_int, phonememode: c_int) -> *const c_char;
    fn espeak_ng_CompileDictionary(dsource: *const c_char, dict_name: *const c_char, log: *mut c_void, flags: c_int, context: *mut c_void) -> c_int;
}

// ---------- safe API ----------

/// One word's start: milliseconds into the audio, and its position in the text (in characters,
/// from 0). With phoneme input the position is into the phoneme text.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Word {
    pub ms: u32,
    pub char_pos: u32,
}

#[derive(Debug, Default)]
pub struct Audio {
    pub sample_rate: u32,
    /// 16-bit mono samples.
    pub samples: Vec<i16>,
    pub words: Vec<Word>,
}

/// How to speak.
#[derive(Clone, Debug)]
pub struct Params<'a> {
    /// An eSpeak language from [`LANGUAGES`].
    pub language: &'a str,
    /// A variant from [`VARIANTS`], or None for the language's default voice.
    pub variant: Option<&'a str>,
    /// Words per minute (80–450; 175 is normal).
    pub wpm: u32,
    /// 0–99; 50 is normal.
    pub pitch: u32,
    /// Pitch range 0–99 (0 = monotone, 50 = normal): lower is calmer.
    pub range: u32,
    /// The text is eSpeak phonemes in `[[ … ]]`.
    pub phonemes: bool,
}

struct Engine {
    sample_rate: u32,
}

static ENGINE: Mutex<Option<Engine>> = Mutex::new(None);

struct Job<'a> {
    audio: Audio,
    cancel: &'a AtomicBool,
}

unsafe extern "C" fn on_synth(wav: *mut c_short, n: c_int, events: *mut Event) -> c_int {
    // SAFETY: eSpeak passes the user_data given to espeak_Synth (a live &mut Job) in every event,
    // `wav` holds `n` samples, and the event list ends with EVENT_LIST_TERMINATED.
    unsafe {
        let job = &mut *((*events).user_data as *mut Job);
        let mut e = events;
        while (*e).kind != EVENT_LIST_TERMINATED {
            if (*e).kind == EVENT_WORD {
                let pos = ((*e).text_position.max(1) - 1) as u32;
                job.audio.words.push(Word { ms: (*e).audio_position.max(0) as u32, char_pos: pos });
            }
            e = e.add(1);
        }
        if !wav.is_null() && n > 0 {
            job.audio.samples.extend_from_slice(std::slice::from_raw_parts(wav, n as usize));
        }
        if job.cancel.load(Ordering::Relaxed) { 1 } else { 0 }
    }
}

#[derive(Debug, PartialEq)]
pub enum Error {
    Init(String),
    Voice(String),
    Synth(i32),
    BadText,
    Cancelled,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Init(e) => write!(f, "couldn't start eSpeak NG: {e}"),
            Error::Voice(v) => write!(f, "eSpeak NG has no voice {v}"),
            Error::Synth(c) => write!(f, "eSpeak NG failed ({c})"),
            Error::BadText => write!(f, "text contains a NUL character"),
            Error::Cancelled => write!(f, "cancelled"),
        }
    }
}
impl std::error::Error for Error {}

/// Start eSpeak with its data unpacked in `dir` (see [`unpack_data`]). Safe to call again.
/// Compile eSpeak's word lists for one language (`dsource` holds `<name>_list`, `<name>_rules`, …)
/// into `<dir>/espeak-ng-data/<name>_dict`, where `dir` is the one given to [`init`] (call it first).
/// For building the data files the app carries (examples/compile-dicts.rs); the app never calls it.
pub fn compile_dictionary(dsource: &Path, name: &str) -> Result<(), Error> {
    let g = ENGINE.lock().unwrap_or_else(|e| e.into_inner());
    if g.is_none() {
        return Err(Error::Init("call init first".into()));
    }
    let mut src = dsource.to_string_lossy().into_owned();
    if !src.ends_with('/') {
        src.push('/');
    }
    let src = CString::new(src).map_err(|_| Error::Init("bad path".into()))?;
    let name_c = CString::new(name).map_err(|_| Error::Init("bad name".into()))?;
    // The language's voice (its lang file must be in the data) selects its phoneme table, which the
    // rules are compiled against.
    // SAFETY: valid NUL-terminated strings; a null log means stderr; serialised by ENGINE.
    if unsafe { espeak_SetVoiceByName(name_c.as_ptr()) } != 0 {
        return Err(Error::Init(format!("no eSpeak voice {name}: add its lang file first")));
    }
    let status = unsafe { espeak_ng_CompileDictionary(src.as_ptr(), name_c.as_ptr(), std::ptr::null_mut(), 0, std::ptr::null_mut()) };
    if status != 0 {
        return Err(Error::Init(format!("compiling {name}: status {status:#x}")));
    }
    Ok(())
}

pub fn init(dir: &Path) -> Result<(), Error> {
    let mut g = ENGINE.lock().unwrap_or_else(|e| e.into_inner());
    if g.is_some() {
        return Ok(());
    }
    unpack_data(dir).map_err(|e| Error::Init(e.to_string()))?;
    let path = CString::new(dir.to_string_lossy().as_bytes()).map_err(|_| Error::Init("bad path".into()))?;
    // SAFETY: plain C calls with a valid NUL-terminated path; serialised by ENGINE.
    let rate = unsafe { espeak_Initialize(AUDIO_OUTPUT_SYNCHRONOUS, 0, path.as_ptr(), 0) };
    if rate <= 0 {
        return Err(Error::Init(format!("error {rate}")));
    }
    unsafe { espeak_SetSynthCallback(on_synth) };
    *g = Some(Engine { sample_rate: rate as u32 });
    Ok(())
}

/// Speak `text` into memory. `cancel` stops it early (returns [`Error::Cancelled`]).
pub fn synth(text: &str, p: &Params, cancel: &AtomicBool) -> Result<Audio, Error> {
    let g = ENGINE.lock().unwrap_or_else(|e| e.into_inner());
    let engine = g.as_ref().ok_or_else(|| Error::Init("not started".into()))?;
    let name = match p.variant {
        Some(v) if VARIANTS.contains(&v) => format!("{}+{v}", p.language),
        _ => p.language.to_string(),
    };
    if !LANGUAGES.contains(&p.language) {
        return Err(Error::Voice(name));
    }
    let cname = CString::new(name.clone()).map_err(|_| Error::Voice(name.clone()))?;
    let ctext = CString::new(text).map_err(|_| Error::BadText)?;
    let mut job = Job { audio: Audio { sample_rate: engine.sample_rate, ..Default::default() }, cancel };
    // SAFETY: valid C strings; `job` outlives the synchronous espeak_Synth call that uses it.
    unsafe {
        if espeak_SetVoiceByName(cname.as_ptr()) != 0 {
            return Err(Error::Voice(name));
        }
        espeak_SetParameter(RATE, p.wpm.clamp(80, 450) as c_int, 0);
        espeak_SetParameter(PITCH, p.pitch.min(99) as c_int, 0);
        espeak_SetParameter(RANGE, p.range.min(99) as c_int, 0);
        let flags = CHARS_UTF8 | if p.phonemes { PHONEMES } else { 0 };
        let bytes = ctext.as_bytes_with_nul();
        let r = espeak_Synth(
            bytes.as_ptr() as *const c_void, bytes.len(), 0, POS_CHARACTER, 0, flags,
            std::ptr::null_mut(), &mut job as *mut Job as *mut c_void,
        );
        espeak_Synchronize();
        if cancel.load(Ordering::Relaxed) {
            return Err(Error::Cancelled);
        }
        if r != 0 {
            return Err(Error::Synth(r));
        }
    }
    Ok(job.audio)
}

/// `text` as IPA phonemes with stress marks, one clause after another joined by a space, the way
/// the `phonemizer` Python package asks eSpeak for them (which the Kokoro voices were trained on).
/// Raw eSpeak output: `_` separates phonemes and may sit at word ends; callers tidy it up.
pub fn text_to_ipa(text: &str, language: &str) -> Result<String, Error> {
    // IPA, with '_' between phonemes (phonemizer's mode: it avoids ties being added).
    ipa(text, language, (b'_' as c_int) << 8 | 0x02)
}

/// `text` as plain IPA (no separators, ties kept), the way Piper asks eSpeak for phonemes (which
/// Piper voices were trained on). Pieces eSpeak returns are joined by a space.
pub fn text_to_ipa_plain(text: &str, language: &str) -> Result<String, Error> {
    ipa(text, language, 0x02)
}

fn ipa(text: &str, language: &str, mode: c_int) -> Result<String, Error> {
    let g = ENGINE.lock().unwrap_or_else(|e| e.into_inner());
    g.as_ref().ok_or_else(|| Error::Init("not started".into()))?;
    if !LANGUAGES.contains(&language) {
        return Err(Error::Voice(language.into()));
    }
    let cname = CString::new(language).map_err(|_| Error::Voice(language.into()))?;
    let ctext = CString::new(text).map_err(|_| Error::BadText)?;
    let mut out = Vec::new();
    // SAFETY: valid C strings; eSpeak advances `ptr` through `ctext` (alive throughout) and sets
    // it to NULL at the end; each returned string is copied before the next call reuses it.
    unsafe {
        if espeak_SetVoiceByName(cname.as_ptr()) != 0 {
            return Err(Error::Voice(language.into()));
        }
        let mut ptr = ctext.as_ptr() as *const c_void;
        let mut guard = 0;
        while !ptr.is_null() && guard < 100_000 {
            guard += 1;
            let p = espeak_TextToPhonemes(&mut ptr, CHARS_UTF8 as c_int, mode);
            if !p.is_null() {
                let s = std::ffi::CStr::from_ptr(p).to_string_lossy().into_owned();
                if !s.is_empty() {
                    out.push(s);
                }
            }
        }
    }
    Ok(out.join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn start() {
        let dir = std::env::temp_dir().join(format!("bsr-espeak-test-{}", std::process::id()));
        init(&dir).unwrap();
    }

    fn p(language: &str, phonemes: bool) -> Params<'_> {
        Params { language, variant: Some("f2"), wpm: 150, pitch: 46, range: 40, phonemes }
    }

    #[test]
    fn speaks_each_language_with_word_times() {
        start();
        let no = AtomicBool::new(false);
        // eSpeak's own quirk: the first synth after a text_to_ipa call (another test may have just
        // made one) loses its first word's event. The app never synthesizes with eSpeak (it only
        // gives phonemes to the neural voices), so a throwaway call is enough here.
        synth("Amen.", &p("en", false), &no).unwrap();
        let en = synth("In the beginning was the Word.", &p("en", false), &no).unwrap();
        assert_eq!(en.sample_rate, 22050);
        assert!(en.samples.len() > 22050, "{} samples", en.samples.len());
        // Unstressed little words ("the") get no event of their own: they run into the next word.
        assert_eq!(en.words.iter().map(|w| w.char_pos).collect::<Vec<_>>(), [0, 7, 17, 25], "{:?}", en.words);
        assert!(en.words.windows(2).all(|w| w[0].ms < w[1].ms));

        let he = synth("[[beReS'it baR'a ?eloh'im]]", &p("he", true), &no).unwrap();
        assert_eq!(he.words.iter().map(|w| w.char_pos).collect::<Vec<_>>(), [2, 11, 17], "{:?}", he.words);
        let grc = synth("Ἐν ἀρχῇ ἦν ὁ λόγος", &p("grc", false), &no).unwrap();
        assert!(grc.words.len() >= 3, "{:?}", grc.words);
        let el = synth("Εν αρχή ήν ο λόγος", &p("el", false), &no).unwrap();
        assert!(el.words.len() >= 3, "{:?}", el.words);
        // Slower speech is longer.
        let slow = synth("In the beginning was the Word.", &Params { wpm: 100, ..p("en", false) }, &no).unwrap();
        assert!(slow.samples.len() > en.samples.len() * 13 / 10);
    }

    #[test]
    fn ipa_phonemes() {
        start();
        let us = text_to_ipa("The Lord is my shepherd", "en-us").unwrap();
        assert_eq!(us.replace('_', ""), "ðə lˈɔːɹd ɪz maɪ ʃˈɛpɚd", "{us}");
        let gb = text_to_ipa("The Lord is my shepherd", "en").unwrap(); // "en" is British English
        assert!(gb.replace('_', "").contains("ʃˈɛpəd"), "{gb}");
        assert!(matches!(text_to_ipa("x", "fi"), Err(Error::Voice(_))));
    }

    #[test]
    fn international_languages() {
        start();
        for (text, lang) in [
            ("فِي ٱلْبَدْءِ خَلَقَ ٱللهُ", "ar"),
            ("در ابتدا، خدا آسمانها و زمین را آفرید", "fa"),
            ("Au commencement, Dieu créa les cieux et la terre", "fr"),
            ("태초에 하나님이 천지를 창조하시니라", "ko"),
            // John 1:1 in each language added for the international voices (from data/).
            ("EN el principio era el Verbo, y el Verbo era con Dios, y el Verbo era Dios.", "es"),
            ("EN el principio era el Verbo, y el Verbo era con Dios, y el Verbo era Dios.", "es-419"),
            ("В начале было Слово, и Слово было у Бога, и Слово было Бог.", "ru"),
            ("У починї було Слово, й Слово було в Бога, й Бог було Слово.", "uk"),
            ("Na počátku bylo Slovo, a to Slovo bylo u Boha, a to Slovo byl Bůh.", "cs"),
            ("Im Anfang war das Wort, und das Wort war bei Gott, und Gott war das Wort.", "de"),
            ("Na początku było Słowo. Było ono u Boga i było Bogiem.", "pl"),
            ("Na počiatku bolo Slovo, to Slovo bolo u Boha, a Boh sám bol tým Slovom.", "sk"),
            ("No princípio era a Palavra, e a Palavra estava com Deus, e a Palavra era Deus.", "pt"),
            ("No princípio era a Palavra, e a Palavra estava com Deus, e a Palavra era Deus.", "pt-br"),
            ("Ban đầu có Ngôi Lời, Ngôi Lời ở cùng Đức Chúa Trời, và Ngôi Lời là Đức Chúa Trời.", "vi"),
            ("Nel principio era la Parola, e la Parola era con Dio, e la Parola era Dio.", "it"),
            ("আদিতে বাক্য ছিলেন, সেই বাক্য ঈশ্বরের সঙ্গে ছিলেন এবং বাক্যই ঈশ্বর ছিলেন।", "bn"),
            ("ஆரம்பத்திலே வார்த்தை இருந்தது, அந்த வார்த்தை தேவனிடம் இருந்தது, அந்த வார்த்தை தேவனாக இருந்தது.", "ta"),
            ("પ્રારંભમાં શબ્દ હતા. તે ઈશ્વરની સાથે હતા. તે ઈશ્વર હતા.", "gu"),
            ("ಆದಿಯಲ್ಲಿ ವಾಕ್ಯವಿತ್ತು; ಆ ವಾಕ್ಯವು ದೇವರೊಂದಿಗಿತ್ತು; ಆ ವಾಕ್ಯವು ದೇವರಾಗಿತ್ತು.", "kn"),
            ("प्रारंभी शब्द होता, शब्द देवासह होता आणि शब्द देव होता.", "mr"),
            ("ప్రారంభంలో వాక్కు ఉన్నాడు. ఆ వాక్కు దేవుడి దగ్గర ఉన్నాడు. ఆ వాక్కు దేవుడే.", "te"),
            ("اِبتدا میں کلام تھا اَور کلام خُدا کے ساتھ تھا اَور کلام خُدا ہی تھا۔", "ur"),
            ("In den beginne was het Woord, en het Woord was bij God, en het Woord was God.", "nl"),
            ("आदिमा वचन हुनुहुन्थ्यो र वचन परमेश्‍वरसँग हुनुहुन्थ्यो। अनि वचन परमेश्‍वर हुनुहुन्थ्यो।", "ne"),
            ("Kezdetben volt az Ige, és az Ige az Istennél volt, és Isten volt az Ige.", "hu"),
            ("I Begyndelsen var Ordet, og Ordet var hos Gud, og Ordet var Gud.", "da"),
            ("У почетку беше Реч, и Реч беше у Бога, и Бог беше Реч.", "sr"),
            ("आदि में वचन था, और वचन परमेश्वर के साथ था, और वचन परमेश्वर था।", "hi"),
            ("Başlangıçta Söz vardı, Söz Allahʼla birlikteydi ve Allah neyse Söz de Oʼydu.", "tr"),
            ("Hapo mwanzo alikuwako Neno, huyo Neno alikuwa pamoja na Mungu, naye Neno alikuwa Mungu.", "sw"),
        ] {
            let ipa = text_to_ipa(text, lang).unwrap();
            println!("{lang}: {ipa}");
            // Real phonemes, not letters spelled out one by one.
            assert!(ipa.chars().filter(|c| c.is_alphabetic()).count() > 10, "{lang}: {ipa}");
            assert!(!ipa.to_lowercase().contains("letter"), "{lang}: {ipa}");
        }
    }

    #[test]
    fn rejects_unknown_voices_and_cancels() {
        start();
        let no = AtomicBool::new(false);
        assert!(matches!(synth("x", &p("fi", false), &no), Err(Error::Voice(_))));
        // A variant not built in falls back to the language's default voice.
        assert!(synth("x", &Params { variant: Some("Demonic"), ..p("en", false) }, &no).is_ok());
        let yes = AtomicBool::new(true);
        assert_eq!(synth("A long text to be cut short.", &p("en", false), &yes).unwrap_err(), Error::Cancelled);
        assert_eq!(synth("a\0b", &p("en", false), &no).unwrap_err(), Error::BadText);
    }
}
