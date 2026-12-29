# Bible Speed Reader

<p align="center">
  <img src="docs/img/logo-dark.jpg" alt="Bible Speed Reader: an open, glowing Bible on a rock beside a wooden cross, under a stormy sky with lightning" width="480">
</p>

An open-source Bible reader built around **RSVP** (rapid serial visual presentation): one word at a
time, at a fixed point on screen, so your eyes never have to move. Only plain words are flashed —
verse numbers, footnotes and headings never enter the RSVP stream — while a small overlay keeps
track of where you are (`John 3:16 · KJV`).

Status: **v0.3.21**, released. 90 Bibles in 62 languages. Downloads, checksums and signatures:
https://biblespeedreader.org

Rust core and Tauri app in `rust/` (see below); the browser version still runs from a local Node service.

## Run it

Requires Node.js 22+ (no npm dependencies).

```sh
cd build-files
npm start            # → http://127.0.0.1:8080/
npm test             # parser, timing, reader, package crypto, notes lock, image metadata, daily plan, Tor client, translations
```

Installed from the AUR, run `bible-speed-reader` (or use the menu entry). It starts the local
service on port 47371 and opens your browser.

### Rust core and app (`rust/`)

```sh
cd rust
cargo test --workspace                       # core, Tor client, app commands, JS↔Rust compatibility
cargo run -p bible-speed-reader              # the desktop app (Tauri 2, WebKitGTK on Linux)
cargo build --release -p bsr                 # package tools: keygen, import-vpl, pack, verify
BSR_SELFTEST=1 XDG_DATA_HOME=$(mktemp -d) cargo run -p bible-speed-reader   # debug builds: drive the real UI and report (own data folder)
```

| Crate | Role |
|---|---|
| `bsr-core` | `.bsr` format (Ed25519, AES-256-GCM, PBKDF2, gzip), importers, text cleanup. Byte-identical to the JS implementation: re-signing any bundled package in Rust gives the same signature. |
| `bsr-net` | Networking through an **embedded Tor client (Arti)**. Users don't install Tor. Each request gets its own circuit, `.onion` works, and nothing falls back to a direct connection. A test forbids direct-socket APIs in the crate. |
| `bsr` | CLI for importing, packaging and signing the Bibles. |
| `bible-speed-reader` | Tauri app. The web view only renders: its CSP allows no network, and package verification, Tor, links and offline speech are handled by Rust commands. |

The reading screen (`app/`) is shared: inside the app it calls Rust over IPC, and in a plain
browser it falls back to the JavaScript implementations.

### Getting around

The top bar holds the translation (with ✓ when it's verified), 🔍 search, <img src="app/img/bookmark.svg" alt="bookmark" height="16"> bookmark this verse, ☰ (My notes, Bookmarks, Memorize, About this translation, Open a file) and ⚙ Settings. Below it, **John 3 ▾** opens a grid of books, then chapters, and takes a typed reference ("John 3:16", "Ps 23"). The bars hide while you read; scroll up or tap to bring them back (Settings → Appearance).

Settings are in sections (Reading, Listening, Appearance, Features, Library, Bookmarks & Notes, Privacy & Security, About), shown in a sidebar on wide screens and as a list on phones, with a search box and a "Reset to defaults" link in some sections.

### Reading modes

| Mode | What it does |
|---|---|
| **⚡ Speed Read** | RSVP: one word at a time at your chosen speed. |
| **📖 Book Mode** | The text as one continuous page: scrolling flows on into the next chapter and book (a heading marks each chapter, a large title each book; chapters are added and dropped as you scroll, `fillPage` in main.js). Tap a verse to move there. **📖 Book**, **🔊 Listen** and **⬚ Select** are at the top, and at rest there is no bottom bar. Listen (or Space) lights up next to Book and brings up the sound controls: ⏮ ⏪ ▶ ⏩ ⏭ and ✕, then voice, speed and pitch. ▶ reads the chapter aloud verse by verse, highlighted as it goes, continuing into the next chapter. |
| **<img src="app/img/bookmark.svg" alt="bookmark" height="16"> Bookmarks** | <img src="app/img/bookmark.svg" alt="bookmark" height="16"> (or B) bookmarks the verse you're reading; press it again to remove it (with Undo). They're listed in ☰ → **Bookmarks**, and can also be one-tap buttons on the bookmarks toolbar (off by default; Settings → Appearance). **☰ Edit** lets you rename them, reorder them, choose which ones are on the toolbar, delete them, or hide the toolbar. They're saved by reference (e.g. John 3:16), so they work in every translation, and kept on this device only. |
| **📝 Notes** | In Book Mode, tap **⬚ Select**, then drag a box over the verses (with a mouse you can simply drag): every verse it touches is selected, and the page scrolls if you drag to the edge. Select switches itself off afterwards, so a finger scrolls the page normally the rest of the time. Choose **📝 Add note** and type with the on-screen or a regular keyboard (Ctrl+Enter saves). Noted verses are underlined with a 📝 to reopen them; ☰ → **📝 My notes** lists them all. Saved by reference on this device only; optionally **encrypted with a passphrase** (Settings → Privacy & Security: AES-256-GCM, key from PBKDF2-SHA256 at 600,000 rounds, held in memory only while unlocked). |
| **† ⇄ Footnotes and cross-references** | The translation's own official notes, in Book Mode: † for footnotes ("Literally *day one*"), ⇄ for notes that cite other verses, with each cited verse a link (and *← Back*). BSB has 4,846 notes, 1,237 of them cross-references; KJV has its 6,959 1611 margin notes. LXX, WLC, BYZ and SBLGNT have none of this kind. Each kind can be switched off in Settings (both on by default). |
| **Simplify** | Settings → **Features** switches each extra on or off: 🔊 Listen, <img src="app/img/bookmark.svg" alt="bookmark" height="16"> Bookmarks, 📝 Personal notes, ⬚ Select, 🔁 Memorize (plus the footnote and cross-reference switches). *Simplest: all off* leaves just reading. Switching a feature off hides its buttons and keys; saved bookmarks and notes are kept. |
| **Walkthrough** | On first start, an animated tour shows each feature with its on/off switch (and the built-in voices), so the app can be set up from the start. Replay it from Settings → **About**, which also has the build notes. |
| **🔁 Memorize** | Pick a verse or range (in Book Mode: tap a verse, then Shift-click or long-press the last one), choose how many times, and repeat it either as speed reading or by listening. A bar shows *repetition 2 of 5*; it stops at the start of the passage so you can try it from memory. |

**Audio uses only the app's own voices.** They're built in and run on the device: no system
text-to-speech (Google's or any other), no browser speech, no online service, so no other app or
server learns what's being read. In a plain browser there's no reading aloud.

| Language | Voices (Settings → Listening → Voice) | Engine |
|---|---|---|
| English | 21 voices: `male-american-1…11`, `male-british-1…4`, `female-american-1…5`, `female-british-1` (chosen by ear: see `Narrator Samples/`; the accent is the first voice's in the blend) | Kokoro-82M v1.0 (Apache-2.0, hexgrad) |
| Hebrew | `male-hebrew-1` (read at a slower pace, 1.5×) | Piper `he_IL-saspeech-medium` (SASPEECH: non-commercial use only) |
| Greek | `female-greek-1` (modern Greek pronunciation) | Piper `el_GR-joy-medium` (CC BY-NC 4.0, speaker Chara Kaltsou) |

Starting voices (`defaults` in `voices/voices.json`): BSB `male-american-1` (Adam), KJV
`male-british-1` (George + Lewis), WLC `male-hebrew-1`, SBLGNT/BYZ/LXX `female-greek-1`. The chosen
voice is kept per translation. The credits are listed in Settings → Listening. The Hebrew and Greek
voices are licensed for non-commercial use only: the app must stay free.

**How it works** (`rust/crates/bsr-app/src/voices.rs`, `rust/crates/bsr-kokoro`):
- The voice files (`voices/voices.json` lists them; `tools/fetch-voices.sh` assembles them, with
  pinned SHA-256s, into `rust/crates/bsr-app/voices-bundle/voices/`, about 215 MB) ship inside the
  app: on Android stored uncompressed in the APK and read in place (no second copy; the APK's
  signature covers them), on Linux in the package's resources. Each model loads on first use.
- ONNX Runtime 1.32 (MIT) runs them: packaged in the APK (`tools/fetch-onnxruntime.sh android`)
  and in the Linux packages (`tools/fetch-onnxruntime.sh linux`); one runtime environment is shared.
- Pronunciation: eSpeak NG 1.52.0 (GPL-3.0-or-later) is compiled in, silently: it only turns
  English (for Kokoro, exactly as the `kokoro-onnx` reference: checked on 6,798 verses) and Greek
  (for Piper, as Piper's own phonemizer: 95 % of 1,309 verses identical, the rest a glide) into
  phonemes, and is never heard. Hebrew is read by the app's own rules (`speech_text.rs`): modern
  Israeli pronunciation, vocal/silent sheva, qamats qatan, furtive patah, matres lectionis, stress
  from the cantillation accents; the divine name יהוה is read as *Adonai* (*Elohim* where pointed so).
- A verse is spoken piece by piece (a sentence; for Hebrew up to each pause): the first piece plays
  while the next is made, and the next verse's first piece is made in advance. Book Mode can
  highlight each word as it's read (on by default for Hebrew and Greek); word times are spread over
  each piece by word length.

**Voice settings** (Settings → Listening): a voice style (*Natural* or *Calm*, the default), the voice, its speed and pitch, and the pause between verses; Hebrew and Greek have
their own speed slider. ▶ Preview plays the current verse. Moving any slider makes the style *Custom*.

`tools/kokoro-mix.py` auditions English blends (Python + `kokoro-onnx`, development only).

### Controls

| Key | Action |
|---|---|
| Space / click the word | Play / pause (Book Mode: Listen / pause) |
| ← / → | Previous / next verse (mirrored for right-to-left texts) |
| Shift+← / → or PgUp / PgDn | Previous / next chapter |
| ↑ / ↓ | Speed ±25 wpm |
| G | Go to reference (`John 3:16`, `jn 3`, `1 Cor 13.4`, `II Kings 2`, `Jude 5`, `תהלים 23`) |
| / | Search (ignores case, punctuation, Greek accents and Hebrew vowel points) |
| P | Switch between Speed Read and Book Mode |
| B | Bookmark this verse / remove its bookmark |
| N | Note on the selected verses (or the current verse) |
| Esc | Clear the selection / stop memorizing |
| M | Memorize the current verse (or the selected range) |
| Esc | Stop memorizing |

When paused, the whole current verse is shown underneath; click any word to start from it.
Reading position is remembered separately for each translation.

### Looks

Settings → Appearance → **Theme**: System (default), Light, Dark, **Light Alt** (warm paper,
white cards) or **Gold Dark** (near-black and gold). **App icon**: any icon the app has had:
the cross in the storm (default), the Bible and cross (dark or light), or the dove. It changes the
icon in the app's bar, and the window and taskbar icon on Linux and Windows (`set_app_icon`);
the installed launcher icon stays the same.

### Command line, for Braille displays and screen readers (Linux and Mac)

The installed app also works in a terminal, with no window: plain text, one verse per line,
no colours or symbols, so it reads well on a refreshable Braille display (BRLTTY, Orca,
VoiceOver) and over SSH. It uses the same verified Bibles and never connects to anything.

```
bible-speed-reader read John 3:16-18            # also: John 3, Psalm 23, Gen 1:1-2:3, Jude 5
bible-speed-reader read Psalm 23 --tr bsb --notes
bible-speed-reader search "living water" --nt   # ignores capitals, Greek accents, Hebrew points
bible-speed-reader list                         # translations, and whether each is verified
bible-speed-reader verify someone-gave-me.bsr   # check a Bible file before opening it
bible-speed-reader shell                        # interactive: nothing reaches the shell history
```

On a Mac the program is `/Applications/Bible Speed Reader.app/Contents/MacOS/bible-speed-reader`.
Not on Windows yet (the Windows app has no console). Shells keep a history of typed commands,
references included; `shell` avoids that (code: `rust/crates/bsr-app/src/cli.rs`).

## Translations

### Included: signed, offline, no limits

| Abbr | Text | Licence |
|---|---|---|
| KJV | King James Version | Public domain |
| BSB | Berean Standard Bible: modern, accurate English, freely licensed | Public domain (2023) |
| WLC | Tanakh, Westminster Leningrad Codex (Masoretic), in Tanakh order with Hebrew book names | Public domain |
| LXX | Septuagint, Greek text of Brenton's edition, including the deuterocanonical books | Public domain |
| SBLGNT | SBL Greek New Testament, the freely licensed critical text (alternative to NA28) | CC BY 4.0 (attribution shown in the app) |
| BYZ | Greek NT, Robinson–Pierpont Majority/Byzantine text (unaccented, unpunctuated) | Public domain |

Sources are eBible.org's verse-per-line exports. For RSVP, the importer removes **formatting only**:
paragraph marks (¶, Hebrew ס/פ), text-critical signs (⸀⸂⸃ ⟦⟧), KJV italics brackets and stray
markup. For the Hebrew *ketiv/qere* it shows the **qere** (the form read aloud). Wording is never
changed, and each package records this under *About this text*.

### Copyrighted translations: not included (awaiting permission)

Copyrighted translations (for example NKJV, NASB, NA28) are **not offered** until each publisher gives written permission.
What we found about their free-use terms (for the permission requests):

| Translation | Publisher | Free allowance | Notes |
|---|---|---|---|
| NKJV | Thomas Nelson | 500 verses **in total** | A daily rotation would exceed it |
| NASB | Lockman Foundation | 1,000 verses in total, ≤ 1,000 stored | Same |
| NA28 | Deutsche Bibelgesellschaft | None for digital use | SBLGNT is included as the free critical text |

To re-enable a translation once permission is granted, add its entry to `LICENSED` in
`app/js/site-config.js` (the expected shape is in the comment there). For a daily reading, also
run a relay for it (none is part of this project) and list it in `config.json`.

## Daily reading (paused)

Built for copyrighted translations whose terms allow limited daily use. It's **switched off**
until permission is granted (see above). Design: the same passage for everyone each UTC day
(`app/js/daily.js`), one call per day to a relay run with the publisher's permission (none
exists yet), and only today's reading stored. Traffic
goes **only through Tor** and fails closed without it.

## Security model

| Goal | Mechanism |
|---|---|
| *Nobody can alter the text* | **Ed25519 signature** over the metadata + SHA-256 of the text, verified on every open. A modified package is refused. |
| *Know who published it* | Trusted publisher keys ship in `trusted-keys.js`. Valid signatures from unknown keys open with an "Unverified publisher" warning and the key's fingerprint. |
| *Hide the contents in transit / on a seized device* | Optional **AES-256-GCM** with **PBKDF2-SHA256 (600k)**. The metadata, signature and publisher key are sealed inside too. |
| *Hide who is reading* | Online requests go only through Tor and fail closed without it. |
| *Users can check there's no backdoor* | Open source (GPL-3.0), no dependencies to audit, reproducible packages from tagged releases. |
| *Nobody hears what's read* | Only the app's own built-in voices: no system or browser text-to-speech, nothing sent anywhere. |
| *Private notes stay private* | Optional passphrase lock on notes and bookmarks (AES-256-GCM, PBKDF2-SHA256 600k). Android: no cloud backup or device-to-device transfer of app data; optional privacy screen (no screenshots, blank in recent apps). |
| *Nothing identifies the makers* | Images carry no metadata (a test enforces it: `tools/strip-metadata.mjs`); builds don't record where they were made (`rust/.cargo/rustc-remap.sh`, `-ffile-prefix-map` for C code). |
| *The website is locked down* | `packaging/web/_headers`: the app's content security policy plus frame blocking, HSTS, `nosniff`, `no-referrer`, a closed `Permissions-Policy` (a test keeps it in step with the app). |

The signature, not the encryption, is what makes tampering detectable: anyone holding a
passphrase could decrypt, edit and re-encrypt, but no one can forge the signature.

### Package format (`.bsr`, v1)

```
"BSR1" | uint32 header length | header JSON | payload
payload = gzip(canonical content JSON)              (plain)
        = AES-256-GCM(gzip(canonical content JSON)) (encrypted)
signature = Ed25519("BSR1-SIGNATURE\n" + canonical(meta) + "\n" + base64(sha256(content JSON)))
```

### Building text packages (`bsr` CLI, in `rust/`)

```sh
bsr key new --out publisher.bsrkey --name "Bible Speed Reader"   # encrypted key; see docs/SIGNING.md
bsr import-vpl engbsb_vpl.txt --id bsb --name "Berean Standard Bible" --abbr BSB \
    --lang en --license "Public Domain" --source https://berean.bible --out data/bsb.json
bsr import-vpl hbo_vpl.txt --id wlc --name "Tanakh — Westminster Leningrad Codex" --abbr WLC \
    --lang he --dir rtl --order tanakh --names he --license "Public Domain" --out data/wlc.json
bsr add-footnotes data/bsb.json --usfm engbsb_usfm/            # official footnotes, beside the verse text
bsr pack data/bsb.json --key publisher.bsrkey --out app/library/bsb.bsr --library
bsr resign app/library --key publisher.bsrkey                    # re-sign everything with a new key
bsr verify app/library/wlc.bsr
```

The JavaScript importing and packaging tools were retired in 0.3.23: `bsr` does all of it.
The remaining `tools/*.js` are for the browser/Node development version.

The Bibles and download lists are signed with the publisher's key (ce59-9c5a-52fd-422c), made in
the key ceremony described in [docs/SIGNING.md](docs/SIGNING.md). Anyone can check a Bible with
`bsr verify` and a download list with `bsr verify-sums`.

## Building packages (local only — nothing is published)

**Bump the version before every build you install** (`tools/bump-version.sh`, next patch number by
default). Android installs an APK over the existing app only when its version code is higher;
the script updates `tauri.conf.json`, the Cargo workspace, `package.json` and the PKGBUILD together.
It also adds an empty entry to **`app/js/build-notes.js`**: write what's new there (shown in
Settings → About → *What's new*); `npm test` fails until the new version has notes.

Released builds are on https://biblespeedreader.org. These commands build the same installable
files on your own machine. To publish your own builds, follow [docs/SIGNING.md](docs/SIGNING.md) first.

| Target | Command (from `rust/crates/bsr-app`) | Output in `rust/target/…` |
|---|---|---|
| Debian/Ubuntu `.deb`, Fedora/openSUSE `.rpm`, any-distro AppImage | `npx @tauri-apps/cli@2.12.6 build` | `release/bundle/{deb,rpm,appimage}/` |
| Android APK (arm64) | `npx @tauri-apps/cli@2.12.6 android build --apk --target aarch64` | `../crates/bsr-app/gen/android/app/build/outputs/apk/` |
| Arch (AUR) | `makepkg` in `packaging/aur/` (builds from a tagged source tarball) | `bible-speed-reader-*.pkg.tar.zst` |

Android builds need a JDK 17+, the Android SDK + NDK (`ANDROID_HOME`, `NDK_HOME`) and rustup's
Android targets (`rustup target add aarch64-linux-android`). The generated Android project in
`rust/crates/bsr-app/gen/android` is committed because it carries our manifest hardening:
the app asks for no permissions at all (not even internet), and backups are disabled so reading data never
lands in cloud backups.

APKs must be signed. Release signing uses the keystore from docs/SIGNING.md §2. Development
APKs here are signed with a throw-away `keys/android-dev.jks` and must not be shared.

## Layout

```
build-files/
├── app/                      the reader (static files)
│   ├── index.html, styles.css
│   ├── img/                  logo mark and favicon
│   ├── js/
│   │   ├── main.js           UI controller (the only DOM code)
│   │   ├── reader.js         playback engine (incl. memorization loops)
│   │   ├── narrator.js       Book Mode audio: verse-by-verse reading, loops
│   │   ├── speech.js         offline speech engines (app / browser)
│   │   ├── voice.js          voice styles: presets, speed, pitch, pause
│   │   ├── tour.js           first-run walkthrough (a step and a switch per feature)
│   │   ├── build-notes.js    what's new in each version (Settings → About)
│   │   ├── bookmarks.js      bookmarks: saved references, toolbar order
│   │   ├── notes.js          personal notes on verse ranges
│   │   ├── footnotes.js      official footnotes: finding verse references (cross-references)
│   │   ├── rsvp.js           tokenizing, pivot letter, word timing
│   │   ├── bible.js          Bible model (incl. partial texts), search
│   │   ├── reference.js      "John 3:16" parser
│   │   ├── books.js          canon + deuterocanon, Tanakh order, Hebrew names
│   │   ├── daily.js          daily rotation within publisher limits
│   │   ├── versification-en.js  generated verse counts
│   │   ├── package.js        .bsr sign / verify / encrypt / decrypt
│   │   ├── trusted-keys.js   publisher keys shown as "Verified"
│   │   └── site-config.js    contact details + licensed-translation links
│   └── library/              signed packages + index.json
├── tools/
│   ├── serve.js              local service (static files + Tor-routed relay endpoint)
│   ├── tor-fetch.js          SOCKS5 client: no DNS leaks, circuit isolation, fail-closed
│   ├── gen-versification.js  the app's English versification table (app/js/versification-en.js)
│   ├── kokoro-mix.py         audition Kokoro voice blends (development only)
│   ├── fetch-voices.sh       assemble the built-in voices (pinned hashes)
│   └── fetch-onnxruntime.sh  ONNX Runtime for the APK and Linux (pinned hashes)
├── voices/voices.json        the built-in voices: presets, files, defaults, credits
├── models/                   development downloads: Kokoro model, ONNX Runtime (git-ignored)
├── packaging/                AUR PKGBUILD, .desktop
├── docs/SIGNING.md           key ceremony: publisher key, Android keystore, release tags
├── test/                     node --test suites
├── config.json               Tor + relay settings
└── keys/                     private signing key (git-ignored, back it up!)
```

## Roadmap

1. **Rust core + Tauri shell** (proposed, not started). It would give one installable app for Linux,
   Windows, macOS, Android and iOS with Tor built in via Arti, so users don't install Tor separately.
   It needs `pacman -S rust`.
2. **Crossover / parallel view:** versification mapping (Psalms LXX vs MT numbering,
   Malachi 4 vs 3:19–24) so the Tanakh, Septuagint and English stay aligned.
3. Offline install (PWA), packages imported from file kept across sessions.
4. UI translations; right-to-left interface for Arabic/Persian/Hebrew speakers.
5. Distribution safety: single-file sideload build, QR passphrase exchange, "panic" clear.
6. Bookmarks, reading plans, multi-word chunks, speed ramp-up.

## Licence

GPL-3.0 ([LICENSE](LICENSE)), with two additional terms under section 7 for our own code: changed
versions must be marked as changed, and no rights are given to the name Bible Speed Reader, its
logo or our keys. See [NOTICE.md](NOTICE.md), which also lists the third-party licences (the
Hebrew and Greek voices are non-commercial). The app is free to everyone, always.
