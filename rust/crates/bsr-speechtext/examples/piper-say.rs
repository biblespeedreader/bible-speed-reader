//! Read text aloud with a Piper voice, through the app's own pronunciation code, into a WAV file.
//! For checking a new language's voice and for making audio Bibles.
//!   cargo run --release -p bsr-speechtext --example piper-say -- RUNTIME.so MODEL.onnx LANG OUT.wav < text.txt
//! Each input line is one verse. The pieces' pauses are kept.
use std::io::Read;
use std::path::Path;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.len() != 4 {
        eprintln!("usage: piper-say RUNTIME MODEL.onnx LANG OUT.wav < text");
        std::process::exit(2);
    }
    let (runtime, model, lang, out) = (Path::new(&a[0]), Path::new(&a[1]), a[2].as_str(), &a[3]);
    bsr_espeak::init(&std::env::temp_dir().join(format!("bsr-piper-say-{}", std::process::id()))).expect("eSpeak");
    let json = std::fs::read(model.with_extension("onnx.json")).expect("the voice's .onnx.json");
    let config = bsr_kokoro::piper::Config::parse(&json).expect("config");
    let rate = config.sample_rate;
    let length = config.length_scale;
    let voice = bsr_kokoro::piper::Voice::load(runtime, model, config, 4).expect("voice");
    let mut text = String::new();
    std::io::stdin().read_to_string(&mut text).unwrap();
    let mut samples: Vec<f32> = Vec::new();
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        for piece in bsr_speechtext::espeak_pieces(line, lang).expect("pieces") {
            eprintln!("{}", piece.say);
            samples.extend(voice.synth(&piece.say, length).expect("synth"));
            samples.extend(std::iter::repeat(0.0).take((rate as f32 * piece.pause) as usize));
        }
    }
    let mut wav = Vec::with_capacity(44 + samples.len() * 2);
    let data = (samples.len() * 2) as u32;
    wav.extend(b"RIFF"); wav.extend((36 + data).to_le_bytes()); wav.extend(b"WAVEfmt ");
    wav.extend(16u32.to_le_bytes()); wav.extend(1u16.to_le_bytes()); wav.extend(1u16.to_le_bytes());
    wav.extend(rate.to_le_bytes()); wav.extend((rate * 2).to_le_bytes()); wav.extend(2u16.to_le_bytes()); wav.extend(16u16.to_le_bytes());
    wav.extend(b"data"); wav.extend(data.to_le_bytes());
    for s in samples {
        wav.extend(((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    std::fs::write(out, wav).expect("write");
}
