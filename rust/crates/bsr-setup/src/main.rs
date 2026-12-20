//! Bible Speed Reader setup for Windows (no NSIS, no administrator rights).
//!
//! The program's own file carries the app after the code (tools/build-release.sh appends it):
//!
//! ```text
//! setup code | entries: (name length u16 LE, name UTF-8, size u64 LE, bytes)… | start u64 LE | "BSRSETUP"
//! ```
//!
//! It installs the app for this Windows user in %LOCALAPPDATA%\Programs\Bible Speed Reader, with a
//! Start menu entry and an entry in Settings → Apps (removed by Uninstall.cmd). If a "Language packs"
//! folder is next to setup.exe, setup lists its languages and copies the ones you tick (Bibles and
//! voices) in beside the app; the app adds them when it opens. Notes and settings live in the user's profile,
//! so installing a newer version over an older one keeps them.
//!
//! `setup.exe --quiet` installs without asking or opening the app (for scripts and testing);
//! problems go to the exit code and stderr instead of a message box.
#![cfg_attr(windows, windows_subsystem = "windows")]

use std::fs::{self, File};
use std::io::{self, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

const MAGIC: &[u8; 8] = b"BSRSETUP";
const NAME: &str = "Bible Speed Reader";
const EXE: &str = "Bible Speed Reader.exe";
const PACKS: &str = "Language packs";
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// One file in the payload: (relative path with `/`, offset in the setup file, size).
type Entry = (String, u64, u64);

/// A payload name is a plain relative path: no drive, no root, no `..`.
fn safe_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('/')
        && !name.contains('\\')
        && !name.contains(':')
        && name.split('/').all(|p| !p.is_empty() && p != "." && p != "..")
}

/// The files appended to `setup`.
fn payload(setup: &Path) -> io::Result<Vec<Entry>> {
    let bad = |m: &str| io::Error::new(io::ErrorKind::InvalidData, m.to_string());
    let mut f = BufReader::new(File::open(setup)?);
    let len = f.seek(SeekFrom::End(0))?;
    if len < 16 {
        return Err(bad("this setup file is damaged (too short)"));
    }
    f.seek(SeekFrom::End(-16))?;
    let mut t = [0u8; 16];
    f.read_exact(&mut t)?;
    if &t[8..] != MAGIC {
        return Err(bad("this setup file is damaged (no app inside)"));
    }
    let start = u64::from_le_bytes(t[..8].try_into().unwrap());
    let end = len - 16;
    if start > end {
        return Err(bad("this setup file is damaged"));
    }
    f.seek(SeekFrom::Start(start))?;
    let mut at = start;
    let mut out = Vec::new();
    while at < end {
        let mut n = [0u8; 2];
        f.read_exact(&mut n)?;
        let mut name = vec![0u8; u16::from_le_bytes(n) as usize];
        f.read_exact(&mut name)?;
        let name = String::from_utf8(name).map_err(|_| bad("a file name inside isn't UTF-8"))?;
        if !safe_name(&name) {
            return Err(bad("a file name inside isn't allowed"));
        }
        let mut s = [0u8; 8];
        f.read_exact(&mut s)?;
        let size = u64::from_le_bytes(s);
        let data = at + 2 + name.len() as u64 + 8;
        if data + size > end {
            return Err(bad("this setup file is damaged (cut short)"));
        }
        out.push((name, data, size));
        at = data + size;
        f.seek(SeekFrom::Start(at))?;
    }
    if !out.iter().any(|(n, _, _)| n == EXE) {
        return Err(bad("the app isn't inside this setup file"));
    }
    Ok(out)
}

/// Write the payload's files into `dest` (the old app files are replaced).
fn extract(setup: &Path, entries: &[Entry], dest: &Path) -> io::Result<()> {
    let mut f = File::open(setup)?;
    for (name, off, size) in entries {
        let to = dest.join(name);
        fs::create_dir_all(to.parent().unwrap())?;
        f.seek(SeekFrom::Start(*off))?;
        let tmp = to.with_extension("part");
        io::copy(&mut (&mut f).take(*size), &mut File::create(&tmp)?)?;
        fs::rename(&tmp, &to)?;
    }
    Ok(())
}

/// Copy a folder and everything in it.
fn copy_dir(from: &Path, to: &Path) -> io::Result<u64> {
    let mut n = 0;
    fs::create_dir_all(to)?;
    for e in fs::read_dir(from)? {
        let e = e?;
        let p = e.path();
        if p.is_dir() {
            n += copy_dir(&p, &to.join(e.file_name()))?;
        } else {
            fs::copy(&p, to.join(e.file_name()))?;
            n += 1;
        }
    }
    Ok(n)
}

/// Removes the Start menu entry, the Settings → Apps entry and the app folder. Notes and settings
/// in the Windows profile stay (delete %LOCALAPPDATA%\org.biblespeedreader.reader to remove them).
fn uninstall_script(dest: &Path) -> String {
    format!(
        "@echo off\r\n\
         echo Removing {NAME} from this computer.\r\n\
         echo Your notes and settings stay in your Windows profile.\r\n\
         del \"%APPDATA%\\Microsoft\\Windows\\Start Menu\\Programs\\{NAME}.lnk\" 2>nul\r\n\
         reg delete \"HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\BibleSpeedReader\" /f >nul 2>nul\r\n\
         cd /d \"%TEMP%\"\r\n\
         (goto) 2>nul & rd /s /q \"{}\"\r\n",
        dest.display()
    )
}

/// The languages in a "Language packs" folder: (folder name, size in bytes), by name.
fn pack_languages(packs: &Path) -> Vec<(String, u64)> {
    fn size(p: &Path) -> u64 {
        fs::read_dir(p).into_iter().flatten().flatten().map(|e| {
            let p = e.path();
            if p.is_dir() { size(&p) } else { e.metadata().map_or(0, |m| m.len()) }
        }).sum()
    }
    let mut v: Vec<(String, u64)> = fs::read_dir(packs).into_iter().flatten().flatten()
        .filter(|e| e.path().is_dir())
        .filter_map(|e| Some((e.file_name().into_string().ok()?, size(&e.path()))))
        .collect();
    v.sort();
    v
}

/// Install the app; from the "Language packs" beside setup, only the `chosen` languages (None: all).
fn install(setup: &Path, dest: &Path, chosen: Option<&[String]>) -> Result<u64, String> {
    let entries = payload(setup).map_err(|e| e.to_string())?;
    fs::create_dir_all(dest).map_err(|e| format!("Couldn't make {}: {e}", dest.display()))?;
    extract(setup, &entries, dest).map_err(|e| {
        format!("Couldn't copy the app: {e}\n\nIf {NAME} is open, close it and run setup again.")
    })?;
    fs::write(dest.join("Uninstall.cmd"), uninstall_script(dest)).map_err(|e| e.to_string())?;
    let Some(packs) = setup.parent().map(|d| d.join(PACKS)).filter(|p| p.is_dir()) else { return Ok(0) };
    let mut n = 0;
    for (lang, _) in pack_languages(&packs) {
        if chosen.is_some_and(|c| !c.contains(&lang)) { continue; }
        n += copy_dir(&packs.join(&lang), &dest.join(PACKS).join(&lang)).map_err(|e| format!("Couldn't copy the {lang} language pack: {e}"))?;
    }
    // Tells the app these were chosen here, so its own language list starts with them ticked.
    if n > 0 && chosen.is_some() {
        fs::write(dest.join(PACKS).join("chosen-in-setup.txt"), "Languages chosen in setup.\r\n").ok();
    }
    Ok(n)
}

#[cfg(windows)]
mod win {
    use std::os::windows::process::CommandExt;
    use std::path::Path;
    use std::process::Command;

    const NO_WINDOW: u32 = 0x0800_0000;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn MessageBoxW(hwnd: *mut core::ffi::c_void, text: *const u16, caption: *const u16, kind: u32) -> i32;
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    /// 0x24 = Yes/No + question; 0x40 = OK + information; 0x10 = OK + error. True for Yes/OK.
    pub fn ask(text: &str, kind: u32) -> bool {
        let r = unsafe { MessageBoxW(std::ptr::null_mut(), wide(text).as_ptr(), wide(super::NAME).as_ptr(), kind) };
        r == 6 || r == 1
    }

    /// Start menu shortcut, made by Windows' shell (IShellLinkW, saved with IPersistFile).
    pub fn shortcut(exe: &Path, dir: &Path, lnk: &Path) -> Result<(), String> {
        use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
        use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
        use windows::core::{Interface, PCWSTR};
        let w = |p: &Path| wide(&p.to_string_lossy());
        unsafe {
            let init = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
            let r = (|| -> windows::core::Result<()> {
                let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
                link.SetPath(PCWSTR(w(exe).as_ptr()))?;
                link.SetWorkingDirectory(PCWSTR(w(dir).as_ptr()))?;
                link.SetIconLocation(PCWSTR(w(exe).as_ptr()), 0)?;
                if let Some(d) = lnk.parent() { let _ = std::fs::create_dir_all(d); }
                link.cast::<IPersistFile>()?.Save(PCWSTR(w(lnk).as_ptr()), true)
            })();
            if init { CoUninitialize(); }
            r.map_err(|e| e.to_string())
        }
    }

    /// The entry in Settings → Apps (this user only).
    pub fn register(dest: &Path, exe: &Path) {
        let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\BibleSpeedReader";
        let uninstall = format!("\"{}\"", dest.join("Uninstall.cmd").display());
        let icon = exe.display().to_string();
        let location = dest.display().to_string();
        for (name, kind, value) in [
            ("DisplayName", "REG_SZ", super::NAME),
            ("DisplayVersion", "REG_SZ", super::VERSION),
            ("Publisher", "REG_SZ", "Bible Speed Reader"),
            ("DisplayIcon", "REG_SZ", icon.as_str()),
            ("InstallLocation", "REG_SZ", location.as_str()),
            ("UninstallString", "REG_SZ", uninstall.as_str()),
            ("NoModify", "REG_DWORD", "1"),
            ("NoRepair", "REG_DWORD", "1"),
        ] {
            let _ = Command::new("reg").args(["add", key, "/v", name, "/t", kind, "/d", value, "/f"])
                .stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null())
                .creation_flags(NO_WINDOW).status();
        }
    }

    /// A small window: tick the languages to install. Some(chosen indexes), or None if cancelled.
    pub fn choose(title: &str, items: &[String]) -> Option<Vec<usize>> {
        use std::cell::RefCell;
        use windows::core::PCWSTR;
        use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
        use windows::Win32::Graphics::Gdi::{GetStockObject, DEFAULT_GUI_FONT};
        use windows::Win32::System::LibraryLoader::GetModuleHandleW;
        use windows::Win32::UI::WindowsAndMessaging::*;

        thread_local! { static RESULT: RefCell<Option<Vec<usize>>> = const { RefCell::new(None) }; static LIST: RefCell<HWND> = RefCell::new(HWND::default()); }
        const OK: usize = 1; const CANCEL: usize = 2; const ALL: usize = 3;
        // ListBox messages and styles (WinUser.h).
        const LB_ADDSTRING: u32 = 0x0180; const LB_SETSEL: u32 = 0x0185; const LB_GETSELCOUNT: u32 = 0x0190; const LB_GETSELITEMS: u32 = 0x0191;
        const LBS_NOTIFY: u32 = 0x0001; const LBS_MULTIPLESEL: u32 = 0x0008; const LBS_NOINTEGRALHEIGHT: u32 = 0x0100;

        unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
            unsafe {
                match msg {
                    WM_COMMAND => {
                        let list = LIST.with(|l| *l.borrow());
                        match wp.0 & 0xffff {
                            OK => {
                                let n = SendMessageW(list, LB_GETSELCOUNT, None, None).0.max(0) as usize;
                                let mut sel = vec![0i32; n];
                                if n > 0 { SendMessageW(list, LB_GETSELITEMS, Some(WPARAM(n)), Some(LPARAM(sel.as_mut_ptr() as isize))); }
                                RESULT.with(|r| *r.borrow_mut() = Some(sel.into_iter().map(|i| i as usize).collect()));
                                let _ = DestroyWindow(hwnd);
                            }
                            CANCEL => { let _ = DestroyWindow(hwnd); }
                            ALL => { SendMessageW(list, LB_SETSEL, Some(WPARAM(1)), Some(LPARAM(-1))); }
                            _ => {}
                        }
                        LRESULT(0)
                    }
                    WM_CLOSE => { let _ = DestroyWindow(hwnd); LRESULT(0) }
                    WM_DESTROY => { PostQuitMessage(0); LRESULT(0) }
                    _ => DefWindowProcW(hwnd, msg, wp, lp),
                }
            }
        }

        unsafe {
            let inst = GetModuleHandleW(None).ok()?;
            let class = wide("BSRSetupLanguages");
            let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst.into(), lpszClassName: PCWSTR(class.as_ptr()),
                hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), hbrBackground: windows::Win32::Graphics::Gdi::HBRUSH((15 + 1) as *mut _), ..Default::default() };
            RegisterClassW(&wc);
            let (w, h) = (440, 520);
            let x = (GetSystemMetrics(SM_CXSCREEN) - w) / 2;
            let y = (GetSystemMetrics(SM_CYSCREEN) - h) / 2;
            let title_w = wide(title);
            let win = CreateWindowExW(WINDOW_EX_STYLE(0), PCWSTR(class.as_ptr()), PCWSTR(title_w.as_ptr()),
                WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_VISIBLE, x, y, w, h, None, None, Some(inst.into()), None).ok()?;
            let font = GetStockObject(DEFAULT_GUI_FONT);
            let child = |class: &str, text: &str, style: u32, ex: u32, x: i32, y: i32, cw: i32, ch: i32, id: usize| {
                let c = wide(class); let t = wide(text);
                let hw = CreateWindowExW(WINDOW_EX_STYLE(ex), PCWSTR(c.as_ptr()), PCWSTR(t.as_ptr()), WINDOW_STYLE(style) | WS_CHILD | WS_VISIBLE,
                    x, y, cw, ch, Some(win), Some(HMENU(id as *mut _)), Some(inst.into()), None).unwrap_or_default();
                SendMessageW(hw, WM_SETFONT, Some(WPARAM(font.0 as usize)), Some(LPARAM(1)));
                hw
            };
            child("STATIC", "Tick the languages to install (Bibles and voices). Click a language to tick or untick it. English, Hebrew and Greek are always included.", 0, 0, 14, 10, 400, 48, 0);
            let list = child("LISTBOX", "", (LBS_NOTIFY | LBS_MULTIPLESEL | LBS_NOINTEGRALHEIGHT) | WS_VSCROLL.0 | WS_TABSTOP.0, 0x200, 14, 62, 400, 360, 10);
            LIST.with(|l| *l.borrow_mut() = list);
            for it in items {
                let t = wide(it);
                SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(t.as_ptr() as isize)));
            }
            child("BUTTON", "Tick all", WS_TABSTOP.0, 0, 14, 432, 100, 30, ALL);
            child("BUTTON", "Install", (BS_DEFPUSHBUTTON as u32) | WS_TABSTOP.0, 0, 210, 432, 100, 30, OK);
            child("BUTTON", "Cancel", WS_TABSTOP.0, 0, 314, 432, 100, 30, CANCEL);
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                if !IsDialogMessageW(win, &msg).as_bool() {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
            RESULT.with(|r| r.borrow_mut().take())
        }
    }

    pub fn open(exe: &Path, dir: &Path) {
        let _ = Command::new(exe).current_dir(dir).spawn();
    }
}

#[cfg(windows)]
fn main() {
    let quiet = std::env::args().skip(1).any(|a| a == "--quiet" || a == "/S");
    let fail = |m: &str| -> ! {
        if quiet { eprintln!("{m}") } else { win::ask(m, 0x10); }
        std::process::exit(1)
    };
    let setup = std::env::current_exe().unwrap_or_else(|e| fail(&format!("Setup couldn't find itself: {e}")));
    let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) else {
        fail("Setup couldn't find your user folder (LOCALAPPDATA).")
    };
    let dest = local.join("Programs").join(NAME);
    let langs = setup.parent().map(|d| pack_languages(&d.join(PACKS))).unwrap_or_default();
    let packs = !langs.is_empty();
    let more = if packs {
        "\n\nNext, choose which other languages to install from the language packs next to setup."
    } else {
        "\n\nIt has the English edition: KJV, BSB, the Hebrew and Greek texts, and English, Hebrew and Greek voices. For other languages, put a \"Language packs\" folder next to setup.exe and run it again."
    };
    if !quiet && !win::ask(&format!("Install {NAME} {VERSION} for you on this computer?\n\nIt goes in {}. No administrator password is needed.{more}", dest.display()), 0x24) {
        return;
    }
    // Which languages: a window with a tick for each (all of them with --quiet).
    let chosen: Option<Vec<String>> = if packs && !quiet {
        let items: Vec<String> = langs.iter().map(|(l, n)| format!("{l}   ({} MB)", (n + 500_000) / 1_000_000)).collect();
        match win::choose(&format!("{NAME} {VERSION}: languages"), &items) {
            Some(picked) => Some(picked.into_iter().filter_map(|i| langs.get(i).map(|(l, _)| l.clone())).collect()),
            None => return,
        }
    } else { None };
    match install(&setup, &dest, chosen.as_deref()) {
        Ok(_) => {
            let exe = dest.join(EXE);
            if let Some(appdata) = std::env::var_os("APPDATA") {
                let lnk = PathBuf::from(appdata).join(r"Microsoft\Windows\Start Menu\Programs").join(format!("{NAME}.lnk"));
                if let Err(e) = win::shortcut(&exe, &dest, &lnk) {
                    if quiet { eprintln!("no Start menu shortcut: {e}"); }
                }
            }
            win::register(&dest, &exe);
            if quiet {
                println!("installed into {}", dest.display());
                return;
            }
            win::ask(&format!("{NAME} is installed. It's in the Start menu.\n\nTo remove it: Settings → Apps → {NAME} → Uninstall."), 0x40);
            win::open(&exe, &dest);
        }
        Err(e) => fail(&format!("Not installed: {e}")),
    }
}

/// On other systems, for testing: `bsr-setup SETUP DEST` unpacks SETUP's app into DEST.
#[cfg(not(windows))]
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let [setup, dest] = a.as_slice() else {
        eprintln!("usage: bsr-setup SETUP.exe DEST   (Windows: just run setup.exe)");
        std::process::exit(2);
    };
    match install(Path::new(setup), Path::new(dest), None) {
        Ok(n) => println!("installed into {dest} ({n} language-pack files)"),
        Err(e) => { eprintln!("{e}"); std::process::exit(1); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    /// A setup file: some "code", then the payload, as tools/build-release.sh writes it.
    fn make(path: &Path, files: &[(&str, &[u8])]) {
        let mut f = File::create(path).unwrap();
        f.write_all(b"MZ pretend program code").unwrap();
        let start = 23u64;
        for (n, d) in files {
            f.write_all(&(n.len() as u16).to_le_bytes()).unwrap();
            f.write_all(n.as_bytes()).unwrap();
            f.write_all(&(d.len() as u64).to_le_bytes()).unwrap();
            f.write_all(d).unwrap();
        }
        f.write_all(&start.to_le_bytes()).unwrap();
        f.write_all(MAGIC).unwrap();
    }

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("bsr-setup-{name}-{}", std::process::id()));
        fs::remove_dir_all(&d).ok();
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn installs_the_app_and_the_language_packs_beside_setup() {
        let d = temp("ok");
        let setup = d.join("setup.exe");
        make(&setup, &[(EXE, b"app"), ("voices/a.onnx", b"voice"), ("README.txt", b"")]);
        fs::create_dir_all(d.join(PACKS).join("Arabic")).unwrap();
        fs::write(d.join(PACKS).join("Arabic").join("svd.bsr"), b"bible").unwrap();
        let dest = d.join("Programs").join(NAME);
        // An older install is replaced.
        fs::create_dir_all(&dest).unwrap();
        fs::write(dest.join(EXE), b"old app").unwrap();
        assert_eq!(install(&setup, &dest, None).unwrap(), 1);
        assert_eq!(fs::read(dest.join(EXE)).unwrap(), b"app");
        assert_eq!(fs::read(dest.join("voices/a.onnx")).unwrap(), b"voice");
        assert_eq!(fs::read(dest.join(PACKS).join("Arabic").join("svd.bsr")).unwrap(), b"bible");
        assert!(fs::read_to_string(dest.join("Uninstall.cmd")).unwrap().contains("rd /s /q"));
        assert!(!dest.join("voices/a.part").exists());
        fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn installs_only_the_chosen_languages() {
        let d = temp("chosen");
        let setup = d.join("setup.exe");
        make(&setup, &[(EXE, b"app")]);
        for (l, f) in [("Arabic", "svd.bsr"), ("French", "lsg.bsr"), ("Korean", "krv.bsr")] {
            fs::create_dir_all(d.join(PACKS).join(l)).unwrap();
            fs::write(d.join(PACKS).join(l).join(f), b"bible").unwrap();
        }
        assert_eq!(pack_languages(&d.join(PACKS)).iter().map(|(l, n)| (l.as_str(), *n)).collect::<Vec<_>>(), [("Arabic", 5), ("French", 5), ("Korean", 5)]);
        let dest = d.join("out");
        assert_eq!(install(&setup, &dest, Some(&["French".to_string()])).unwrap(), 1);
        assert!(dest.join(PACKS).join("French").join("lsg.bsr").exists());
        assert!(!dest.join(PACKS).join("Arabic").exists() && !dest.join(PACKS).join("Korean").exists());
        assert!(dest.join(PACKS).join("chosen-in-setup.txt").is_file());
        fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn refuses_damaged_or_unsafe_setup_files() {
        let d = temp("bad");
        let dest = d.join("out");
        let s = d.join("s.exe");
        fs::write(&s, b"MZ just code, nothing appended").unwrap();
        assert!(install(&s, &dest, None).is_err());
        for evil in ["../evil.exe", "/etc/x", "C:/x", "a\\b", "a//b", "./a"] {
            make(&s, &[(EXE, b"app"), (evil, b"x")]);
            assert!(payload(&s).is_err(), "{evil}");
        }
        make(&s, &[("other.exe", b"app")]);
        assert!(payload(&s).is_err(), "no app inside");
        // Cut short: the last file is shorter than it says.
        make(&s, &[(EXE, b"app")]);
        let mut b = fs::read(&s).unwrap();
        let t = b.split_off(b.len() - 16);
        b.truncate(b.len() - 1);
        b.extend_from_slice(&t);
        fs::write(&s, b).unwrap();
        assert!(payload(&s).is_err());
        assert!(!dest.join(EXE).exists());
        fs::remove_dir_all(&d).ok();
    }
}
