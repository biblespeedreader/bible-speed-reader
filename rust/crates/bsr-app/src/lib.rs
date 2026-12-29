//! Bible Speed Reader app shell (Tauri 2).
//!
//! Trust boundary: the web view only renders. It has no network access (CSP allows nothing but
//! IPC) and no file-system access. Everything that decides what the reader sees happens here:
//! packages are verified in Rust (`bsr-core`), and the only network traffic is today's licensed
//! reading, fetched through the embedded Tor client (`bsr-net`), which fails closed.

mod addons;
mod audio;
#[cfg(all(desktop, not(windows)))]
mod cli;
mod speech;
mod voices;

use zeroize::Zeroizing;
use std::sync::Arc;
use std::time::SystemTime;

use base64::prelude::*;
use bsr_core::{trusted_keys_from_js, unpack_raw, TrustedKey};
use bsr_net::relay::{fetch_daily, utc_date, DailyError};
use bsr_net::{Tor, TorDirs};
use serde_json::{json, Value};
use tauri::ipc::{InvokeBody, Request};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_opener::OpenerExt;
use tokio::sync::Mutex;

/// Errors cross the IPC boundary as `{code, message}`, matching `PackageError` in the UI.
type CmdResult<T> = Result<T, Value>;

fn err(code: &str, message: impl ToString) -> Value {
    json!({ "code": code, "message": message.to_string() })
}

#[derive(Debug, Default, serde::Deserialize)]
struct Config {
    #[serde(default)]
    relays: Vec<String>,
}

struct AppState {
    trusted: Vec<TrustedKey>,
    config: Config,
    tor: Mutex<Option<Arc<Tor>>>,
}

fn asset(app: &AppHandle, path: &str) -> Option<Vec<u8>> {
    app.asset_resolver().get(path.to_string()).map(|a| a.bytes().to_vec())
}

/// Library files are plain names like `kjv.bsr` — never paths.
fn valid_library_file(name: &str) -> bool {
    name.ends_with(".bsr")
        && name.len() <= 64
        && name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_' || b == b'.')
        && !name.starts_with('.')
        && !name.contains("..")
}

/// The verified content goes to the WebView as the signed JSON text itself (RawValue): Rust doesn't
/// build it in memory only to write it out again (efficiency audit 2026-12-28).
#[derive(serde::Serialize)]
struct Opened {
    meta: Value,
    content: Box<serde_json::value::RawValue>,
    verification: bsr_core::Verification,
}

fn open(bytes: &[u8], passphrase: Option<&str>, trusted: &[TrustedKey]) -> CmdResult<Opened> {
    let u = unpack_raw(bytes, passphrase, trusted).map_err(|e| err(e.code(), e))?;
    let content = String::from_utf8(u.content_json)
        .ok()
        .and_then(|s| serde_json::value::RawValue::from_string(s).ok())
        .ok_or_else(|| err("tampered", "Package content is not valid."))?;
    Ok(Opened { meta: u.meta, content, verification: u.verification })
}

/// Open a package bundled with the app (`app/library/<file>`).
#[tauri::command]
fn open_library_package(app: AppHandle, state: State<'_, AppState>, file: String, passphrase: Option<String>) -> CmdResult<Opened> {
    if !valid_library_file(&file) {
        return Err(err("format", "Not a library package name."));
    }
    let bytes = asset(&app, &format!("library/{file}")).ok_or_else(|| err("format", format!("{file} is not installed.")))?;
    let passphrase = passphrase.map(Zeroizing::new); // wiped from memory when done
    open(&bytes, passphrase.as_ref().map(|p| p.as_str()), &state.trusted)
}

/// A file's bytes from a command's body. The desktop apps send them raw; Android's WebView can't
/// hand a request body to the app, so there Tauri sends them as a JSON array of numbers instead.
fn body_bytes(body: &InvokeBody) -> Option<std::borrow::Cow<'_, [u8]>> {
    match body {
        InvokeBody::Raw(b) => Some(std::borrow::Cow::Borrowed(b.as_slice())),
        InvokeBody::Json(Value::Array(a)) => a
            .iter()
            .map(|v| v.as_u64().and_then(|n| u8::try_from(n).ok()))
            .collect::<Option<Vec<u8>>>()
            .map(std::borrow::Cow::Owned),
        _ => None,
    }
}

/// Open a package the reader chose from disk. The raw bytes are the request body; an optional
/// passphrase arrives base64-encoded in the `x-bsr-passphrase` header (headers must be ASCII).
#[tauri::command]
fn open_package_bytes(request: Request<'_>, state: State<'_, AppState>) -> CmdResult<Opened> {
    let Some(bytes) = body_bytes(request.body()) else {
        return Err(err("format", "Expected the file's bytes."));
    };
    let passphrase = match request.headers().get("x-bsr-passphrase") {
        Some(h) => {
            let raw = Zeroizing::new(BASE64_STANDARD.decode(h.as_bytes()).map_err(|_| err("passphrase", "Bad passphrase encoding."))?);
            Some(Zeroizing::new(std::str::from_utf8(&raw).map_err(|_| err("passphrase", "Bad passphrase encoding."))?.to_owned()))
        }
        None => None,
    };
    open(&bytes, passphrase.as_ref().map(|p| p.as_str()), &state.trusted)
}

async fn tor(app: &AppHandle, state: &AppState) -> CmdResult<Arc<Tor>> {
    let mut slot = state.tor.lock().await;
    if let Some(t) = slot.as_ref() {
        return Ok(t.clone());
    }
    let paths = app.path();
    let state_dir = paths.app_local_data_dir().map_err(|e| err("tor", e))?.join("tor-state");
    let cache_dir = paths.app_cache_dir().map_err(|e| err("tor", e))?.join("tor-cache");
    let t = Arc::new(
        Tor::bootstrap(TorDirs { state: &state_dir, cache: &cache_dir })
            .await
            .map_err(|e| err("tor", format!("{e}. Nothing was sent.")))?,
    );
    *slot = Some(t.clone());
    Ok(t)
}

/// Today's reading of a licensed translation, via Tor → relay → publisher API.
#[tauri::command]
async fn daily_reading(app: AppHandle, state: State<'_, AppState>, translation: String) -> CmdResult<Value> {
    if state.config.relays.is_empty() {
        return Err(err("relay", DailyError::NoRelay));
    }
    let tor = tor(&app, &state).await?;
    let today = utc_date(SystemTime::now());
    fetch_daily(tor.as_ref(), &state.config.relays, &translation, &today)
        .await
        .map_err(|e| err(if matches!(e, DailyError::TorUnavailable(_)) { "tor" } else { "relay" }, e))
}

/// Open a publisher / contact link in the system browser. Only https: and mailto: are allowed.
#[tauri::command]
fn open_external(app: AppHandle, url: String) -> Result<(), String> {
    let ok = (url.starts_with("https://") || url.starts_with("mailto:")) && url.len() < 2048 && !url.chars().any(char::is_control);
    if !ok {
        return Err("Only https and mailto links can be opened.".into());
    }
    app.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())
}

/// Can this language be read aloud? `{ok, engine?, reason?}`. Only the app's own voices are
/// used: built in, or added as voice packs.
#[tauri::command]
async fn speech_check(app: AppHandle, voices: State<'_, Arc<voices::Voices>>, lang: String) -> CmdResult<Value> {
    ensure_voice_files(&app, &voices).await.ok();
    Ok(if voices.speaks(&lang) {
        json!({ "ok": true, "engine": "built-in voices", "lang": speech::voice_lang(&lang) })
    } else {
        json!({ "ok": false, "reason": "There's no voice for this language in the app. You can add one in Settings → 📚 Library → Add Bibles and voices." })
    })
}

/// The voices for a language: `[{id, name}]`.
#[tauri::command]
async fn speech_voices(app: AppHandle, voices: State<'_, Arc<voices::Voices>>, lang: String) -> CmdResult<Value> {
    ensure_voice_files(&app, &voices).await.ok();
    Ok(Value::Array(voices.list(&lang)))
}

/// For Settings: the languages read aloud, each translation's and language's starting voice, and
/// the voices' credits.
#[tauri::command]
async fn speech_setup(app: AppHandle, voices: State<'_, Arc<voices::Voices>>) -> CmdResult<Value> {
    ensure_voice_files(&app, &voices).await.ok();
    let langs: Vec<Value> = speech::TEXT_LANGS.iter().map(|(code, name)| json!({ "lang": code, "name": name, "ok": voices.speaks(code) })).collect();
    Ok(json!({ "langs": langs, "defaults": voices.defaults(), "credits": voices.credits() }))
}

// ---------- add-ons: Bibles and voices added from a file (addons.rs) ----------

#[tauri::command]
fn addon_begin(addons: State<'_, Arc<addons::Addons>>) -> CmdResult<u64> {
    addons.begin().map_err(|e| err("addon", e))
}

/// One piece of the file: the raw bytes are the body, the token is in `x-bsr-token`.
#[tauri::command]
fn addon_chunk(request: Request<'_>, addons: State<'_, Arc<addons::Addons>>) -> CmdResult<()> {
    let Some(bytes) = body_bytes(request.body()) else {
        return Err(err("addon", "Expected the file's bytes."));
    };
    let token = request.headers().get("x-bsr-token").and_then(|h| h.to_str().ok()?.parse().ok()).ok_or_else(|| err("addon", "No transfer token."))?;
    addons.chunk(token, &bytes).map_err(|e| err("addon", e))
}

/// Check the whole file and keep it if it's a voice pack or a trusted Bible.
#[tauri::command]
async fn addon_finish(
    addons: State<'_, Arc<addons::Addons>>,
    voices: State<'_, Arc<voices::Voices>>,
    state: State<'_, AppState>,
    token: u64,
) -> CmdResult<Value> {
    let (a, v, trusted) = (addons.inner().clone(), voices.inner().clone(), state.trusted.clone());
    tokio::task::spawn_blocking(move || a.finish(token, &v, &trusted)).await.map_err(|e| err("addon", e))?.map_err(|e| err("addon", e))
}

#[tauri::command]
fn addon_cancel(addons: State<'_, Arc<addons::Addons>>, token: u64) {
    addons.cancel(token);
}

#[tauri::command]
fn addon_list(addons: State<'_, Arc<addons::Addons>>) -> Value {
    addons.list()
}

#[tauri::command]
fn addon_remove(addons: State<'_, Arc<addons::Addons>>, voices: State<'_, Arc<voices::Voices>>, kind: String, file: String) -> CmdResult<()> {
    addons.remove(&kind, &file, &voices).map_err(|e| err("addon", e))
}

/// Open an added Bible (`addons/bibles/<file>`); it is verified again, like any package.
#[tauri::command]
fn open_addon_package(addons: State<'_, Arc<addons::Addons>>, state: State<'_, AppState>, file: String) -> CmdResult<Opened> {
    let path = addons.path("bible", &file).ok_or_else(|| err("format", format!("{file} is not installed.")))?;
    let bytes = std::fs::read(path).map_err(|e| err("format", e))?;
    open(&bytes, None, &state.trusted)
}

/// Android: share this app and/or added files (`[[kind, file], …]`) through the share sheet.
#[tauri::command]
#[allow(unused_variables)]
async fn share_files(app: AppHandle, addons: State<'_, Arc<addons::Addons>>, apk: bool, files: Vec<(String, String)>) -> CmdResult<()> {
    let paths: Vec<String> = files.iter()
        .map(|(k, f)| addons.path(k, f).map(|p| p.to_string_lossy().into_owned()).ok_or_else(|| err("share", format!("{f} is not installed."))))
        .collect::<Result<_, _>>()?;
    #[cfg(target_os = "android")]
    return app.state::<speech::SystemBars>().share(apk, paths).await.map_err(|e| err("share", e));
    #[cfg(not(target_os = "android"))]
    Err(err("share", "Sharing from the app is only on Android. On a computer, copy the files from the download page."))
}

/// Where an installer leaves language packs for the reader to choose from: next to the program
/// ("Language packs", Windows and the Linux tarball), in the app's resources (Mac, .deb), the
/// system folder optional Linux packages fill, and BSR_PACKS (Tails and the Live USB).
fn pack_dirs(app: &AppHandle) -> Vec<std::path::PathBuf> {
    let mut v: Vec<std::path::PathBuf> = std::env::var_os("BSR_PACKS").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    if let Some(exe_dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.to_path_buf())) {
        v.push(exe_dir.join("Language packs"));
    }
    if let Ok(r) = app.path().resource_dir() {
        v.push(r.join("Language packs"));
    }
    if cfg!(target_os = "linux") {
        v.push("/usr/share/bible-speed-reader/packs".into());
    }
    v.retain(|d| d.is_dir());
    v.dedup();
    v
}

/// The language packs waiting beside the app: `[{path, kind, file, title, lang, size, installed}]`.
#[tauri::command]
async fn bundled_packs(app: AppHandle, addons: State<'_, Arc<addons::Addons>>, voices: State<'_, Arc<voices::Voices>>) -> CmdResult<Value> {
    let dirs = pack_dirs(&app);
    let have = addons.list();
    let mut packs = tauri::async_runtime::spawn_blocking(move || addons::packs_in(&dirs)).await.map_err(|e| err("packs", e))?;
    for p in &mut packs {
        let installed = if p["kind"] == "voice" {
            voices.has_all(p["files"].as_array().map(Vec::as_slice).unwrap_or_default())
        } else {
            let id = p["id"].as_str().unwrap_or_default();
            asset(&app, &format!("library/{id}.bsr")).is_some() || have["bibles"].as_array().into_iter().flatten().any(|b| b["id"] == id)
        };
        p["installed"] = json!(installed);
        // Languages ticked in the Windows setup (bsr-setup leaves this file beside them): ticked here too.
        let chosen = p["path"].as_str().and_then(|f| std::path::Path::new(f).parent()?.parent().map(|d| d.join("chosen-in-setup.txt").is_file()));
        p["chosen"] = json!(chosen.unwrap_or(false));
    }
    Ok(json!(packs))
}

/// Add the chosen language packs (paths from `bundled_packs`, nothing else).
#[tauri::command]
async fn install_bundled(app: AppHandle, addons: State<'_, Arc<addons::Addons>>, voices: State<'_, Arc<voices::Voices>>, state: State<'_, AppState>, paths: Vec<String>) -> CmdResult<Value> {
    let dirs = pack_dirs(&app);
    let (addons, voices, trusted) = (addons.inner().clone(), voices.inner().clone(), state.trusted.clone());
    tauri::async_runtime::spawn_blocking(move || {
        let known: Vec<String> = addons::packs_in(&dirs).iter().filter_map(|p| p["path"].as_str().map(String::from)).collect();
        let mut done = Vec::new();
        let mut failed = Vec::new();
        for p in paths {
            if !known.contains(&p) {
                failed.push(json!({ "path": p, "error": "That isn't one of the language packs beside the app." }));
                continue;
            }
            match addons.add_path(std::path::Path::new(&p), &voices, &trusted) {
                Ok(r) => done.push(r),
                Err(e) => failed.push(json!({ "path": p, "error": e })),
            }
        }
        json!({ "done": done, "failed": failed })
    }).await.map_err(|e| err("packs", e))
}

/// "Slim down" (Full International): save the chosen built-in Bibles (`library/<file>`) and the
/// voices for the chosen languages as files, then hand them to the share sheet (Android) so the
/// reader can keep them ("Save to Files") and add them to the Lite app. Returns `{files, bytes}`.
#[tauri::command]
#[allow(unused_variables)]
async fn export_for_lite(app: AppHandle, voices: State<'_, Arc<voices::Voices>>, bibles: Vec<String>, langs: Vec<String>, share: bool) -> CmdResult<Value> {
    let dir = app.path().app_cache_dir().map_err(|e| err("export", e))?.join("export");
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).map_err(|e| err("export", e))?;
    let mut paths = Vec::new();
    for file in &bibles {
        if !valid_library_file(file) {
            return Err(err("export", format!("{file} is not a library package name.")));
        }
        let bytes = asset(&app, &format!("library/{file}")).ok_or_else(|| err("export", format!("{file} is not in this app.")))?;
        let p = dir.join(file);
        std::fs::write(&p, bytes).map_err(|e| err("export", e))?;
        paths.push(p);
    }
    let voices = voices.inner().clone();
    let vdir = dir.clone();
    let packs = tauri::async_runtime::spawn_blocking(move || {
        langs.iter().map(|l| voices.export_packs(l, &vdir)).collect::<Result<Vec<_>, _>>()
    }).await.map_err(|e| err("export", e))?.map_err(|e| err("export", e))?;
    paths.extend(packs.into_iter().flatten());
    let bytes: u64 = paths.iter().filter_map(|p| std::fs::metadata(p).ok()).map(|m| m.len()).sum();
    let files: Vec<String> = paths.iter().map(|p| p.to_string_lossy().into_owned()).collect();
    #[cfg(target_os = "android")]
    if share && !files.is_empty() {
        app.state::<speech::SystemBars>().share(false, files.clone()).await.map_err(|e| err("share", e))?;
    }
    Ok(json!({ "files": files, "bytes": bytes }))
}

/// `{platform, certificate?}`: on Android, the SHA-256 of this copy's signing certificate.
#[tauri::command]
#[allow(unused_variables)]
async fn app_info(app: AppHandle) -> Value {
    #[cfg(target_os = "android")]
    {
        let mut v = app.state::<speech::SystemBars>().app_info().await.unwrap_or_else(|_| json!({}));
        v["platform"] = json!("android");
        return v;
    }
    #[cfg(not(target_os = "android"))]
    json!({ "platform": std::env::consts::OS })
}

/// Android: find the voice files in the APK the first time they're needed.
async fn ensure_voice_files(app: &AppHandle, voices: &voices::Voices) -> CmdResult<()> {
    if voices.has_source() {
        return Ok(());
    }
    #[cfg(target_os = "android")]
    {
        let (apk, files) = app.state::<speech::SystemBars>().voice_assets().await.map_err(|e| err("speech", e))?;
        voices.set_source(voices::Source::Apk { apk, files });
        return Ok(());
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        Err(err("speech", "The voice files are missing from this installation."))
    }
}

/// Read one verse aloud; returns when it has been spoken or was stopped. `on_event` gets
/// `{words: [[ms, word number], …]}` as each part starts, for highlighting. `ahead`: the
/// following verses, prepared while this one plays (`next`: just the next one, as before 0.3.19).
#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn speak(
    app: AppHandle,
    voices: State<'_, Arc<voices::Voices>>,
    id: u64,
    text: String,
    lang: String,
    rate: f64,
    pitch: Option<f64>,
    voice: Option<String>,
    next: Option<String>,
    ahead: Option<Vec<String>>,
    on_event: tauri::ipc::Channel<Value>,
) -> CmdResult<()> {
    let style = speech::Style { rate, pitch: pitch.unwrap_or(1.0), voice: voice.unwrap_or_default() };
    speech::validate(&text, &lang, &style).map_err(|e| err("speech", e))?;
    ensure_voice_files(&app, &voices).await?;
    // At most 20,000 characters ahead in all (a chapter's worth is far less).
    let mut budget = 20_000usize;
    let next: Vec<String> = ahead
        .unwrap_or_else(|| next.into_iter().collect())
        .into_iter()
        .take(50)
        .take_while(|n| !n.contains('\0') && n.len() <= budget && { budget -= n.len(); true })
        .collect();
    let events = on_event.clone();
    let send = move |times: Vec<(u32, u32)>| {
        let _ = events.send(json!({ "words": times }));
    };
    let voice = style.voice.clone();
    voices.inner().speak(id, &text, &lang, &style, next, send).await.map_err(|e| err("speech", e))?;
    // The natural English voice can't keep up on this device: say so (the page offers the fast one).
    if voices.too_slow(&voice, &lang) {
        let _ = on_event.send(json!({ "slow": true }));
    }
    Ok(())
}

/// Get a language's voice ready in the background (loaded and run once), so Listen starts sooner.
#[tauri::command]
async fn speech_warm(app: AppHandle, voices: State<'_, Arc<voices::Voices>>, lang: String, voice: Option<String>) -> CmdResult<()> {
    let style = speech::Style { voice: voice.unwrap_or_default(), ..Default::default() };
    speech::validate("", &lang, &style).map_err(|e| err("speech", e))?;
    ensure_voice_files(&app, &voices).await?;
    voices.inner().warm(&lang, &style.voice).await.map_err(|e| err("speech", e))
}

/// Stop reading (only what was started at or before `up_to`).
#[tauri::command]
fn speech_stop(voices: State<'_, Arc<voices::Voices>>, up_to: Option<u64>) {
    voices.stop(up_to.unwrap_or(u64::MAX));
}

/// The system bars' sizes on Android (`{top, right, bottom, left}` in CSS px); null elsewhere.
#[tauri::command]
async fn system_insets(app: tauri::AppHandle) -> Value {
    #[cfg(target_os = "android")]
    {
        return app.state::<speech::SystemBars>().insets().await;
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        Value::Null
    }
}

/// Settings → Appearance → App icon: the window's own icon (title bar, taskbar, Alt+Tab) on
/// Linux and Windows. The launcher icons that came with the install stay as they are; on Android
/// and macOS (where the Dock uses the app bundle's icon) this does nothing.
#[tauri::command]
fn set_app_icon(window: tauri::Window, icon: String) -> CmdResult<()> {
    #[cfg(desktop)]
    {
        let bytes: &[u8] = match icon.as_str() {
            "bible-light" => include_bytes!("../icons/alt/light-256.png"),
            "dove" => include_bytes!("../icons/alt/dove-256.png"),
            "globe" => include_bytes!("../icons/alt/globe-256.png"),
            _ => include_bytes!("../icons/128x128@2x.png"), // "default", "bible-dark": the installed one
        };
        let image = tauri::image::Image::from_bytes(bytes).map_err(|e| err("system", e))?;
        window.set_icon(image).map_err(|e| err("system", e))?;
    }
    #[cfg(not(desktop))]
    let _ = (window, icon);
    Ok(())
}

/// Android's privacy screen (no screenshots, blank in recent apps). Returns whether this device
/// has it (false on desktop, where it does nothing).
#[tauri::command]
async fn system_secure(app: tauri::AppHandle, on: bool) -> CmdResult<bool> {
    #[cfg(target_os = "android")]
    {
        app.state::<speech::SystemBars>().set_secure(on).await.map_err(|e| err("system", e))?;
        return Ok(true);
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (app, on);
        Ok(false)
    }
}

/// Debug builds only: `BSR_SELFTEST=1` runs the UI's self-check in a hidden window, prints the
/// report and exits. Lets CI (and us) exercise the real web view, IPC and CSP without a person.
#[cfg(debug_assertions)]
#[tauri::command]
fn selftest_mode() -> bool {
    std::env::var_os("BSR_SELFTEST").is_some()
}

/// Debug builds only: the self-test's progress, one line per check, so a hang shows where.
#[cfg(debug_assertions)]
#[tauri::command]
fn selftest_log(line: String) {
    println!("SELFTEST-STEP {line}");
}

/// Debug builds on Linux only: resize the window and save a picture of it as
/// `$BSR_SNAPSHOT_DIR/<name>.png`, to check the layout at phone size. Without that variable,
/// nothing is saved.
#[cfg(all(debug_assertions, target_os = "linux"))]
#[tauri::command]
async fn selftest_snapshot(app: AppHandle, name: String, width: f64, height: f64) -> Result<bool, String> {
    let Some(dir) = std::env::var_os("BSR_SNAPSHOT_DIR") else { return Ok(false) };
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Err("bad name".into());
    }
    let path = std::path::PathBuf::from(dir).join(format!("{name}.png"));
    let w = app.get_webview_window("main").ok_or("no window")?;
    // A hidden window doesn't resize, so it's shown while the pictures are taken.
    w.show().map_err(|e| e.to_string())?;
    w.set_size(tauri::LogicalSize::new(width, height)).map_err(|e| e.to_string())?;
    tokio::time::sleep(std::time::Duration::from_millis(600)).await;
    let (tx, rx) = tokio::sync::oneshot::channel::<Result<(), String>>();
    w.with_webview(move |pv| {
        use webkit2gtk::WebViewExt;
        pv.inner().snapshot(webkit2gtk::SnapshotRegion::Visible, webkit2gtk::SnapshotOptions::NONE, None::<&gio::Cancellable>, move |res| {
            let saved = res.map_err(|e| e.to_string()).and_then(|surface| {
                let mut f = std::fs::File::create(&path).map_err(|e| e.to_string())?;
                surface.write_to_png(&mut f).map_err(|e| e.to_string())
            });
            let _ = tx.send(saved);
        });
    })
    .map_err(|e| e.to_string())?;
    rx.await.map_err(|e| e.to_string())??;
    Ok(true)
}
#[cfg(all(debug_assertions, not(target_os = "linux")))]
#[tauri::command]
fn selftest_snapshot() -> bool {
    false
}

#[cfg(debug_assertions)]
#[tauri::command]
fn selftest_report(app: AppHandle, report: Value) {
    println!("SELFTEST {report}");
    app.exit(if report["ok"] == true { 0 } else { 1 });
}

fn load_config(app: &AppHandle) -> Config {
    // A user/administrator file overrides the defaults shipped with the app.
    let user = app.path().app_config_dir().ok().map(|d| d.join("config.json"));
    let text = user
        .and_then(|p| std::fs::read_to_string(p).ok())
        .unwrap_or_else(|| include_str!("../../../../config.json").to_string());
    serde_json::from_str(&text).unwrap_or_default()
}

#[cfg(debug_assertions)]
fn handlers() -> impl Fn(tauri::ipc::Invoke) -> bool + Send + Sync + 'static {
    tauri::generate_handler![open_library_package, open_package_bytes, daily_reading, open_external, speech_check, speech_voices, speech_setup, speak, speech_warm, speech_stop, system_insets, system_secure, set_app_icon, addon_begin, addon_chunk, addon_finish, addon_cancel, addon_list, addon_remove, open_addon_package, share_files, export_for_lite, bundled_packs, install_bundled, app_info, selftest_mode, selftest_log, selftest_report, selftest_snapshot]
}
#[cfg(not(debug_assertions))]
fn handlers() -> impl Fn(tauri::ipc::Invoke) -> bool + Send + Sync + 'static {
    tauri::generate_handler![open_library_package, open_package_bytes, daily_reading, open_external, speech_check, speech_voices, speech_setup, speak, speech_warm, speech_stop, system_insets, system_secure, set_app_icon, addon_begin, addon_chunk, addon_finish, addon_cancel, addon_list, addon_remove, open_addon_package, share_files, export_for_lite, bundled_packs, install_bundled, app_info]
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // The self-test adds and removes notes, bookmarks and a lock: never against someone's real data.
    // On Linux it needs its own data folder (XDG_DATA_HOME), e.g. BSR_SELFTEST=1 XDG_DATA_HOME=$(mktemp -d).
    #[cfg(debug_assertions)]
    if selftest_mode() && cfg!(target_os = "linux") && std::env::var_os("XDG_DATA_HOME").is_none_or(|d| d.is_empty()) {
        eprintln!("BSR_SELFTEST needs its own data folder: set XDG_DATA_HOME to an empty directory.");
        std::process::exit(2);
    }
    let context = tauri::generate_context!();
    // `bible-speed-reader read John 3` and friends: answered in the terminal, no window (cli.rs).
    // Not on Windows yet: the app is a windowed program there, so it has no console to print to.
    #[cfg(all(desktop, not(windows)))]
    {
        let args: Vec<String> = std::env::args().skip(1).collect();
        let get = |path: &str| context.assets().get(&path.into()).map(|b| b.into_owned());
        let env = cli::Env {
            resources: tauri::utils::platform::resource_dir(context.package_info(), &tauri::Env::default()).ok(),
            identifier: context.config().identifier.clone(),
        };
        if let Some(code) = cli::main(&args, &get, &env) {
            std::process::exit(code);
        }
    }
    let builder = tauri::Builder::default().plugin(tauri_plugin_opener::init());
    #[cfg(target_os = "android")]
    let builder = builder.plugin(speech::init());
    builder
        .setup(|app| {
            let handle = app.handle().clone();
            #[allow(unused_mut)]
            let mut trusted = asset(&handle, "js/trusted-keys.js")
                .map(|b| trusted_keys_from_js(&String::from_utf8_lossy(&b)))
                .unwrap_or_default();
            // Debug builds only: extra keys for testing with development-signed packs.
            #[cfg(debug_assertions)]
            if let Some(js) = std::env::var_os("BSR_EXTRA_TRUSTED").and_then(|p| std::fs::read_to_string(p).ok()) {
                trusted.extend(trusted_keys_from_js(&js));
            }
            let config = load_config(&handle);
            app.manage(AppState { trusted, config, tor: Mutex::new(None) });
            // eSpeak NG's pronunciation data (phonemes only, never heard) is unpacked here.
            let espeak_dir = app.path().app_cache_dir().map(|d| d.join("voice")).unwrap_or_else(|_| std::env::temp_dir().join("bsr-voice"));
            let resources = app.path().resource_dir().ok();
            let runtimes = voices::runtime_candidates(resources.as_deref());
            // Android finds the voice files in the APK on first use (ensure_voice_files).
            let source = if cfg!(target_os = "android") { None } else { voices::desktop_source(resources.as_deref()) };
            let voices = Arc::new(voices::Voices::new(espeak_dir, runtimes, source));
            // Bibles and voices the reader has added (addons.rs), in the app's private storage.
            // On Android under files/, the only part of it the share sheet may be given.
            let sub = if cfg!(target_os = "android") { "files/addons" } else { "addons" };
            let addon_dir = app.path().app_local_data_dir().map(|d| d.join(sub)).unwrap_or_else(|_| std::env::temp_dir().join("bsr-addons"));
            let addons = Arc::new(addons::Addons::new(addon_dir));
            addons.load_voices(&voices);
            app.manage(voices);
            app.manage(addons);
            #[cfg(debug_assertions)]
            if std::env::var_os("BSR_SELFTEST").is_some() {
                if let Some(w) = app.get_webview_window("main") {
                    w.hide().ok();
                }
            }
            Ok(())
        })
        .invoke_handler(handlers())
        .run(context)
        .expect("error while running Bible Speed Reader");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn library_names_cannot_escape() {
        for ok in ["kjv.bsr", "sblgnt.bsr", "my_text-2.bsr"] {
            assert!(valid_library_file(ok), "{ok}");
        }
        for bad in ["../keys/x.bsr", "/etc/passwd", "kjv.json", ".bsr", "a..b.bsr", "KJV.bsr", "x/y.bsr", "x\\y.bsr"] {
            assert!(!valid_library_file(bad), "{bad}");
        }
    }

    #[test]
    fn file_bytes_arrive_raw_or_as_a_json_array() {
        assert_eq!(body_bytes(&InvokeBody::Raw(vec![0, 7, 255])).as_deref(), Some(&[0u8, 7, 255][..]));
        assert_eq!(body_bytes(&InvokeBody::Json(json!([0, 7, 255]))).as_deref(), Some(&[0u8, 7, 255][..]));
        for bad in [json!([256]), json!([-1]), json!([1.5]), json!(["1"]), json!({"0": 1}), json!(null)] {
            assert!(body_bytes(&InvokeBody::Json(bad.clone())).is_none(), "{bad}");
        }
    }

    #[test]
    fn errors_have_the_ui_shape() {
        let e = open(b"nope", None, &[]).unwrap_err();
        assert_eq!(e["code"], "format");
        assert!(e["message"].as_str().unwrap().contains(".bsr"));
    }
}
