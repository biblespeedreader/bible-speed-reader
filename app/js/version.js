// The app's version, loaded at start (the bug report and Settings → About). The build notes
// (build-notes.js) load only when About is shown. tools/bump-version.sh sets this, and
// test/version.test.js checks it matches tauri.conf.json and the newest build notes.
export const VERSION = '0.3.23';
