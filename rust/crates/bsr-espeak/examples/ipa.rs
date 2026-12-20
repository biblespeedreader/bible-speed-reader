//! Print eSpeak's IPA for each argument: ipa LANG TEXT…
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    bsr_espeak::init(&std::env::temp_dir().join(format!("bsr-ipa-{}", std::process::id()))).unwrap();
    for t in &a[1..] {
        println!("{t}\t{}", bsr_espeak::text_to_ipa_plain(t, &a[0]).unwrap());
    }
}
