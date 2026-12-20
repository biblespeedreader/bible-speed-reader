//! Compile eSpeak NG dictionaries from its word lists (dictsource), for adding a language to the
//! data the app carries. Run: cargo run --release -p bsr-espeak --example compile-dicts -- OUT_DIR DICTSOURCE ar fa fr …
//! The dictionaries appear in OUT_DIR/espeak-ng-data/<name>_dict.
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.len() < 3 {
        eprintln!("usage: compile-dicts OUT_DIR DICTSOURCE NAME…");
        std::process::exit(2);
    }
    let out = std::path::Path::new(&a[0]);
    bsr_espeak::init(out).expect("init");
    for name in &a[2..] {
        bsr_espeak::compile_dictionary(std::path::Path::new(&a[1]), name).unwrap_or_else(|e| panic!("{e}"));
        let f = out.join("espeak-ng-data").join(format!("{name}_dict"));
        println!("{}: {} bytes", f.display(), std::fs::metadata(&f).map(|m| m.len()).unwrap_or(0));
    }
}
