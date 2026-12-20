//! Compiles eSpeak NG 1.52.0 (vendored in `espeak-ng/`, tag 1.52.0, commit 4870adfa) as a static
//! library: the synthesizer only, without audio output, MBROLA, sonic or the C++ speech player.

use std::path::PathBuf;

fn main() {
    let root = PathBuf::from("espeak-ng");
    let lib = root.join("src/libespeak-ng");
    let ucd = root.join("src/ucd-tools/src");
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());

    let windows = std::env::var("CARGO_CFG_TARGET_OS").unwrap() == "windows";
    // WASI (the website's reader, bsr-webvoice) has no mkstemp either; sound icons aren't used.
    let wasi = std::env::var("CARGO_CFG_TARGET_OS").unwrap() == "wasi";
    let mut config = String::from(if windows || wasi { "#define HAVE_MKSTEMP 0\n" } else { "#define HAVE_MKSTEMP 1\n" });
    config.push_str(
        "#define USE_ASYNC 0\n#define USE_KLATT 1\n#define USE_LIBPCAUDIO 0\n\
         #define USE_LIBSONIC 0\n#define USE_MBROLA 0\n#define USE_SPEECHPLAYER 0\n#define PACKAGE_VERSION \"1.52.0\"\n",
    );
    if windows {
        // POSIX bits eSpeak NG uses that MSVC's C library spells differently (see win-compat/).
        config.push_str(
            "#include <sys/stat.h>\n#include <string.h>\n#include <stdlib.h>\n\
             #ifndef S_ISDIR\n#define S_ISDIR(m) (((m) & _S_IFMT) == _S_IFDIR)\n#endif\n\
             #define strerror_r(e, b, n) strerror_s((b), (n), (e))\n\
             #define usleep(us) Sleep((DWORD)((us) / 1000))\n",
        );
    }
    std::fs::write(out.join("config.h"), config).unwrap();

    let sources = [
        "common.c", "mnemonics.c", "error.c", "ieee80.c", "compiledata.c", "compiledict.c", "dictionary.c",
        "encoding.c", "intonation.c", "langopts.c", "numbers.c", "phoneme.c", "phonemelist.c", "readclause.c",
        "setlengths.c", "soundicon.c", "spect.c", "ssml.c", "synthdata.c", "synthesize.c", "tr_languages.c",
        "translate.c", "translateword.c", "voices.c", "wavegen.c", "speech.c", "espeak_api.c", "klatt.c",
    ];
    let mut b = cc::Build::new();
    if std::env::var("CARGO_CFG_TARGET_OS").unwrap() == "macos" {
        b.include("mac-compat");
    }
    if wasi {
        b.file("wasi-compat/wasi-compat.c");
    }
    if windows {
        b.include("win-compat").define("_USE_MATH_DEFINES", None).define("_CRT_SECURE_NO_WARNINGS", None);
    }
    b.files(sources.iter().map(|s| lib.join(s)))
        .files(["case.c", "categories.c", "ctype.c", "proplist.c", "scripts.c", "tostring.c"].iter().map(|s| ucd.join(s)))
        .include(&out)
        .include(root.join("src/include"))
        .include(ucd.join("include"))
        .include(&lib)
        .define("LIBESPEAK_NG_EXPORT", "1")
        // Never used: the app always passes the data directory it unpacked.
        .define("PATH_ESPEAK_DATA", "\"/nonexistent/espeak-ng-data\"")
        // Don't record where it was built (assert messages, debug info): see .cargo/rustc-remap.sh.
        .flag_if_supported(format!("-ffile-prefix-map={}=/bsr", root.display()))
        .flag_if_supported(format!("-ffile-prefix-map={}=/build", out.display()))
        .flag_if_supported("-fwrapv")
        .flag_if_supported("-fno-exceptions")
        .flag_if_supported("-std=c99")
        .define("_GNU_SOURCE", None)
        .warnings(false);
    b.compile("espeak-ng");
    if !windows {
        println!("cargo:rustc-link-lib=m");
    }
    println!("cargo:rerun-if-changed=espeak-ng");
    println!("cargo:rerun-if-changed=win-compat");
    println!("cargo:rerun-if-changed=mac-compat");
    println!("cargo:rerun-if-changed=wasi-compat");
}
