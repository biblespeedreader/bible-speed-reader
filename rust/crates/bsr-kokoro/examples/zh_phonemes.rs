//! Mandarin phonemes for each line of a file, one line out per line in (tools/check-zh-g2p.py).
//!
//!     cargo run --release -p bsr-kokoro --no-default-features --example zh_phonemes -- zh-g2p.txt lines.txt
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let zh = bsr_kokoro::zh::Zh::parse(&std::fs::read(&a[0]).expect("data")).expect("parse");
    let text = std::fs::read_to_string(&a[1]).expect("lines");
    let mut out = String::new();
    for line in text.lines() {
        out.push_str(&zh.phonemes(line));
        out.push('\n');
    }
    print!("{out}");
}
