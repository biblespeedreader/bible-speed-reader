// Settings → Library: Bibles (.bsr) and voices (.bsv) added from a file, and (Android) sharing the
// app and those files with someone nearby. The checking happens in Rust (src/addons.rs): a voice
// must be one of this app's own voices, unchanged; a Bible must be signed by a trusted publisher.

/** Files go to the app in pieces of this size, so a 100 MB voice never sits in memory at once. */
import { t } from './i18n.js';

const CHUNK = 4 * 1024 * 1024;

const mb = (n) => `${(n / 1e6).toFixed(n < 1e7 ? 1 : 0)} MB`;

/** Send a file to the app and keep it if it checks out. `onProgress(fraction)`. */
export async function addFile(native, file, onProgress = () => {}) {
  const token = await native.invoke('addon_begin');
  try {
    for (let at = 0; at < file.size; at += CHUNK) {
      const bytes = new Uint8Array(await file.slice(at, at + CHUNK).arrayBuffer());
      await native.invoke('addon_chunk', bytes, { headers: { 'x-bsr-token': String(token) } });
      onProgress(Math.min(1, (at + CHUNK) / file.size));
    }
  } catch (e) {
    native.invoke('addon_cancel', { token }).catch(() => {});
    throw e;
  }
  return native.invoke('addon_finish', { token });
}

/**
 * Wire up the Library pane's add-on controls.
 * `changed(result)` runs after something is added or removed (to refresh the Bible and voice lists).
 */
export function initAddons({ native, toast, changed, langName }) {
  const $ = (id) => document.getElementById(id);
  const box = $('addonBox');
  if (!native) { box.hidden = true; return { refresh: async () => {} }; }
  const input = $('addonInput');
  const status = $('addonStatus');
  const list = $('addonList');
  let info = { platform: '' };
  let added = { bibles: [], voices: [] };

  const say = (text, cls = 'hint') => { status.className = cls; status.textContent = text; status.hidden = !text; };

  async function refresh() {
    try { added = await native.invoke('addon_list'); } catch { added = { bibles: [], voices: [] }; }
    const rows = [
      ...added.bibles.map((b) => ({ kind: 'bible', file: b.file, label: `📖 ${b.abbr ?? b.id} — ${b.name}`, size: b.size })),
      ...added.voices.map((v) => ({ kind: 'voice', file: v.file, label: `🔊 ${v.title}`, size: v.size })),
    ];
    list.replaceChildren(...rows.map((r) => {
      const row = document.createElement('div');
      row.className = 'row addon';
      const name = document.createElement('span');
      name.textContent = `${r.label} `;
      const size = document.createElement('span');
      size.className = 'hint';
      size.textContent = `(${mb(r.size)})`;
      name.append(size);
      const rm = document.createElement('button');
      rm.type = 'button';
      rm.textContent = t('Remove');
      rm.addEventListener('click', async () => {
        if (!confirm(t('Remove {name} from this device?', { name: r.label.slice(2) }))) return;
        try { await native.invoke('addon_remove', { kind: r.kind, file: r.file }); } catch (e) { toast(e?.message ?? String(e), true); }
        await refresh();
        changed?.({ kind: r.kind, removed: r.file });
      });
      row.append(name, rm);
      return row;
    }));
    if (!rows.length) {
      const p = document.createElement('p');
      p.className = 'hint';
      p.textContent = t('Nothing added yet.');
      list.append(p);
    }
  }

  $('addAddon').addEventListener('click', () => input.click());
  input.addEventListener('change', async () => {
    // Several files can be chosen at once (e.g. everything saved by "Slim down").
    const files = [...(input.files ?? [])];
    input.value = '';
    if (!files.length) return;
    const button = $('addAddon');
    button.disabled = true;
    const done = [];
    const failed = [];
    for (const [i, file] of files.entries()) {
      const of = files.length > 1 ? ` (${t('{n} of {total}', { n: i + 1, total: files.length })})` : '';
      say(t('Adding {file}…', { file: `${file.name}${of}` }));
      try {
        const r = await addFile(native, file, (f) => say(`${t('Adding {file}…', { file: `${file.name}${of}` })} ${Math.round(f * 100)}%${f >= 1 ? ` — ${t('checking it')}` : ''}`));
        done.push(r);
        changed?.(r);
      } catch (e) {
        failed.push(`${file.name}: ${e?.message ?? e}`);
      }
    }
    await refresh();
    button.disabled = false;
    const what = (r) => (r.kind === 'voice' ? t('{name}. You can choose it in Listening.', { name: r.title }) : t('{name}. It\'s in the translation menu.', { name: r.title }));
    const ok = done.length === 1 ? `✓ ${t('Added: {what}', { what: what(done[0]) })}` : done.length ? `✓ ${t('Added {n}: {names}.', { n: done.length, names: done.map((r) => r.title).join(', ') })}` : '';
    const bad = failed.length ? t('Not added: {list}', { list: failed.join(' · ') }) : '';
    say([ok, bad].filter(Boolean).join(' '), bad ? 'hint warn' : 'hint ok');
  });

  // ---------- sharing (Android) ----------
  const dialog = $('shareDialog');
  const choices = $('shareChoices');
  async function openShare() {
    await refresh();
    const item = (value, text, checked) => {
      const l = document.createElement('label');
      l.className = 'row check';
      const c = document.createElement('input');
      c.type = 'checkbox'; c.value = value; c.checked = checked;
      l.append(c, ` ${text}`);
      return l;
    };
    choices.replaceChildren(
      item('apk', `📱 ${{ lite: t('This app (Lite), version {version}', { version: info.version ?? '' }), international: t('This app (Full International), version {version}', { version: info.version ?? '' }) }[info.edition] ?? t('This app, version {version}', { version: info.version ?? '' })}`, true),
      ...added.bibles.map((b) => item(`bible:${b.file}`, `📖 ${b.abbr ?? b.id} — ${b.name} (${mb(b.size)})`, false)),
      ...added.voices.map((v) => item(`voice:${v.file}`, `🔊 ${v.title} (${mb(v.size)})`, false)),
    );
    $('shareCert').textContent = info.certificate ?? t('unknown');
    dialog.showModal();
  }
  $('shareGo').addEventListener('click', async (e) => {
    e.preventDefault();
    const picked = [...choices.querySelectorAll('input:checked')].map((c) => c.value);
    const apk = picked.includes('apk');
    const files = picked.filter((v) => v !== 'apk').map((v) => v.split(':'));
    if (!apk && !files.length) { toast(t('Choose something to share.'), true); return; }
    dialog.close();
    try { await native.invoke('share_files', { apk, files }); } catch (e2) { toast(e2?.message ?? String(e2), true); }
  });

  native.invoke('app_info').then((i) => {
    info = i ?? info;
    if (info.platform === 'android') {
      $('shareRow').hidden = false;
      $('shareApp').addEventListener('click', openShare);
    }
  }).catch(() => {});

  refresh();
  return { refresh, voices: () => added.voices, bibles: () => added.bibles, langName };
}
