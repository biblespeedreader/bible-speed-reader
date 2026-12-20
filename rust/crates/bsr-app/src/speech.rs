//! Reading aloud: settings shared by every voice, and (Android) the small system plugin.
//!
//! The app speaks only with its own built-in voices (`voices.rs`): no system text-to-speech
//! service (Google's, speech-dispatcher…) is ever used, so nothing about what's read leaves the
//! app, and no other app is involved.

/// The languages of the bundled texts, for the settings screen: (code, name).
pub const TEXT_LANGS: &[(&str, &str)] = &[("en", "English"), ("he", "Hebrew"), ("grc", "Greek"), ("ar", "Arabic"), ("fa", "Persian"), ("fr", "French"), ("ko", "Korean"),
    ("es", "Spanish"), ("pt", "Portuguese"), ("de", "German"), ("ru", "Russian"), ("uk", "Ukrainian"), ("pl", "Polish"), ("cs", "Czech"), ("sk", "Slovak"), ("it", "Italian"), ("nl", "Dutch"), ("hu", "Hungarian"), ("da", "Danish"), ("tr", "Turkish"), ("vi", "Vietnamese"), ("hi", "Hindi"), ("ur", "Urdu"), ("bn", "Bengali"), ("ta", "Tamil"), ("te", "Telugu"), ("mr", "Marathi"), ("gu", "Gujarati"), ("kn", "Kannada"), ("ne", "Nepali"), ("sw", "Swahili"), ("sr", "Serbian"), ("zh", "Chinese"),
];

/// How to speak: the user's voice settings. `voice` is an id from `voices()`, or "" for the default.
#[derive(Clone, Debug)]
pub struct Style {
    /// 1.0 = normal speed.
    pub rate: f64,
    /// 1.0 = the voice's normal pitch.
    pub pitch: f64,
    pub voice: String,
}

impl Default for Style {
    fn default() -> Self {
        Style { rate: 1.0, pitch: 1.0, voice: String::new() }
    }
}

/// Checks on what the UI passes (the text may come from an unsigned package).
pub fn validate(text: &str, lang: &str, style: &Style) -> Result<(), String> {
    if text.len() > 20_000 || text.contains('\0') {
        return Err("Text too long to speak.".into());
    }
    let mut parts = lang.split('-');
    let primary = parts.next().unwrap_or("");
    let ok_primary = (2..=3).contains(&primary.len()) && primary.bytes().all(|b| b.is_ascii_lowercase());
    let ok_rest = parts.all(|p| (1..=8).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_alphanumeric()));
    if !ok_primary || !ok_rest {
        return Err("Bad language code.".into());
    }
    if !(0.25..=3.0).contains(&style.rate) {
        return Err("Bad speech rate.".into());
    }
    if !(0.5..=1.5).contains(&style.pitch) {
        return Err("Bad speech pitch.".into());
    }
    let v = &style.voice;
    let ok_voice = v.len() <= 100 && !v.starts_with('-') && v.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_:.".contains(&b));
    if !ok_voice {
        return Err("Bad voice name.".into());
    }
    Ok(())
}

/// The voice language for a text language: Hebrew and Aramaic → "he", ancient Greek → "grc".
pub fn voice_lang(lang: &str) -> &str {
    match lang {
        "hbo" | "arc" | "he" => "he",
        "grc" | "el" => "grc",
        l if l.starts_with("en") => "en",
        other => other,
    }
}

#[cfg(target_os = "android")]
pub use android::{init, SystemBars};

#[cfg(target_os = "android")]
mod android {
    use std::collections::HashMap;
    use std::path::PathBuf;

    use serde_json::{json, Value};
    use tauri::plugin::{Builder, PluginHandle, TauriPlugin};
    use tauri::{Manager, Wry};

    /// `org.biblespeedreader.reader.SystemPlugin` (gen/android/…/MainActivity.kt).
    pub struct SystemBars(PluginHandle<Wry>);

    pub fn init() -> TauriPlugin<Wry> {
        Builder::new("system")
            .setup(|app, api| {
                let bars = api.register_android_plugin("org.biblespeedreader.reader", "SystemPlugin")?;
                app.manage(SystemBars(bars));
                Ok(())
            })
            .build()
    }

    impl SystemBars {
        /// `{top, right, bottom, left}` in CSS px: the room the status and navigation bars (and
        /// the keyboard) take, since the app draws edge to edge.
        pub async fn insets(&self) -> Value {
            self.0.run_mobile_plugin_async::<Value>("insets", json!({})).await.unwrap_or(Value::Null)
        }

        /// The privacy screen: no screenshots or screen recording, blank in the recent-apps view.
        pub async fn set_secure(&self, on: bool) -> Result<(), String> {
            self.0.run_mobile_plugin_async::<Value>("setSecure", json!({ "on": on })).await.map(|_| ()).map_err(|e| e.to_string())
        }

        /// Hand files to Android's share sheet (Quick Share, Bluetooth, file-sharing apps…).
        /// `apk`: include this app itself. `files`: added Bibles and voices (full paths).
        pub async fn share(&self, apk: bool, files: Vec<String>) -> Result<(), String> {
            self.0.run_mobile_plugin_async::<Value>("share", json!({ "apk": apk, "files": files })).await.map(|_| ()).map_err(|e| e.to_string())
        }

        /// `{certificate: "AB:CD:…", version}`: the SHA-256 of the certificate this app is signed
        /// with, for comparing a received copy with the one on our website.
        pub async fn app_info(&self) -> Result<Value, String> {
            self.0.run_mobile_plugin_async::<Value>("appInfo", json!({})).await.map_err(|e| e.to_string())
        }

        /// Where the voice files are: the APK, and each file's (offset, length) in it (they're
        /// stored uncompressed, so they're read in place).
        pub async fn voice_assets(&self) -> Result<(PathBuf, HashMap<String, (u64, u64)>), String> {
            let v = self.0.run_mobile_plugin_async::<Value>("voiceAssets", json!({})).await.map_err(|e| e.to_string())?;
            let apk = v["apk"].as_str().ok_or("no APK path")?;
            let mut files = HashMap::new();
            for (name, at) in v["files"].as_object().ok_or("no voice files")? {
                let (Some(off), Some(len)) = (at[0].as_u64(), at[1].as_u64()) else { continue };
                files.insert(name.clone(), (off, len));
            }
            Ok((PathBuf::from(apk), files))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn style(rate: f64, pitch: f64, voice: &str) -> Style {
        Style { rate, pitch, voice: voice.into() }
    }

    #[test]
    fn validation() {
        assert!(validate("In the beginning", "en", &Style::default()).is_ok());
        assert!(validate("λόγος", "grc", &style(2.0, 0.8, "female-greek-1")).is_ok());
        assert!(validate("x", "en", &style(1.0, 1.0, "kokoro:male-american-1")).is_ok());
        for (lang, rate) in [("EN", 1.0), ("e", 1.0), ("en-", 1.0), ("en", 0.1), ("en", 9.0)] {
            assert!(validate("x", lang, &style(rate, 1.0, "")).is_err(), "{lang} {rate}");
        }
        for pitch in [0.1, 2.0] {
            assert!(validate("x", "en", &style(1.0, pitch, "")).is_err(), "{pitch}");
        }
        for voice in ["-x", "a b", "a/b", "x;y", &"v".repeat(101)] {
            assert!(validate("x", "en", &style(1.0, 1.0, voice)).is_err(), "{voice}");
        }
        assert!(validate("a\0b", "en", &Style::default()).is_err());
        assert!(validate(&"a".repeat(20_001), "en", &Style::default()).is_err());
    }

    #[test]
    fn voice_languages() {
        assert_eq!([voice_lang("hbo"), voice_lang("he"), voice_lang("grc"), voice_lang("el"), voice_lang("en-US"), voice_lang("de")], ["he", "he", "grc", "grc", "en", "de"]);
    }
}
