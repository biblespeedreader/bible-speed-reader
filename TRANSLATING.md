# Helping with the app's language

The app's screens are in English, Arabic, Bengali, Spanish, Persian, French, Hindi, Indonesian,
Korean, Portuguese, Russian, Swahili, Turkish, Urdu and Chinese. Apart from English, they were
translated with computer help, and not all of them have been checked by native speakers yet.
Corrections from people who read these languages well are very welcome.

Only help if it is safe for you. A GitHub account can identify you; the Requests form on our onion
site (over Tor Browser) needs no account. Don't include your name or where you live.

## Three ways to help

1. **No code:** open an issue with the **Fix the app's wording** form: one correction per line.
2. **Without a GitHub account:** on our onion site, open Requests and choose
   "A correction to the app's wording".
3. **A pull request:** edit your language's file in `app/i18n/` (for example `app/i18n/es.json`).

Corrections are included in the next version. This repository receives each version as one
commit, so pull requests are not merged here: accepted changes are applied to the next version
and the pull request is closed with its version number. You are not named anywhere unless you ask.

## How the files work

- `app/i18n/en.json` lists every English text in the app, with where it appears.
- `app/i18n/LANG.json` is `{"English text": "translation"}`. Anything missing is shown in English.
- `app/i18n/index.json` names the languages.

## Rules

1. Copy the English text (the left side) exactly; change only the translation.
2. Keep every `{placeholder}` exactly, untranslated; you may move it.
3. Keep HTML tags (`<strong>`, `<span class="…">`, `<img …>`) exactly, in the same order.
4. Plurals: an entry may be `{"one": "…", "other": "…"}` with your language's plural forms
   (Unicode CLDR: zero, one, two, few, many, other); `other` is required.
5. Keep as they are: Bible Speed Reader, Speed Reader Lite, Tor, Tor Browser, I2P, Signal,
   file types (.bsr, .bsv), keys (Space, Esc, Shift+←), emoji and symbols.
6. Buttons and menus must stay short: phones are narrow.
7. Use the words the churches in your language use, and the same word for the same thing
   everywhere. Messages about privacy, Tor, locks and passphrases must say exactly what the
   English says.
8. Bible text is never changed here: only the app's own words.

To check a file before sending: `python3 -I tools/i18n-extract.py check`.
