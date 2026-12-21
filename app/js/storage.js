// Settings → Library → Languages & storage.
//
// • Languages: which languages' Bibles show in the translation menu. Editions with many languages
//   (Full International) ask once at the start ("Choose your languages"); it can be changed here
//   any time, and hiding a language deletes nothing.
// • Slim down (Android, Full International): Android can't make an installed app smaller, so the
//   app saves the Bibles and voices for the shown languages as files (.bsr, .bsv). The reader adds
//   them to the small Lite app and uninstalls this one. On a computer, added Bibles and voices are
//   removed in the list above, which frees the space at once.
// Everything here is fixed text or textContent: nothing from a package is parsed as HTML.

/** The Bibles every edition has: never exported for Lite (Lite has them already). */
import { byPriority } from './language-priority.js';
import { t, tn, uiLang } from './i18n.js';

export const BASE = new Set(['kjv', 'bsb', 'wlc', 'lxx', 'sblgnt', 'byz']);
/** Ask "Choose your languages" at the start when the app has Bibles in more languages than this. */
const ASK_ABOVE = 3;

const mb = (n) => `${(n / 1e6).toFixed(n < 1e7 ? 1 : 0)} MB`;

/**
 * `index`: the built-in library (`library/index.json` packages); `prefs.hiddenLangs`: languages
 * left out of the translation menu; `reload()`: rebuild the menu after a change.
 */
export function initStorage({ native, prefs, savePrefs, langName, index, reload, toast, added = async () => {} }) {
  /** A language's name at the start of a line: capitalized (Russian and others write them in lower case). */
  const lead = (l) => { const n = langName(l); return n.charAt(0).toLocaleUpperCase(uiLang()) + n.slice(1); };
  const $ = (id) => document.getElementById(id);
  const dialog = $('langDialog');
  const list = $('langChoices');
  const langs = [...new Set(index.map((p) => p.lang))];
  const count = (l) => index.filter((p) => p.lang === l).length;
  const size = (l) => index.filter((p) => p.lang === l).reduce((s, p) => s + (p.size ?? 0), 0);
  const shown = () => langs.filter((l) => !prefs.hiddenLangs.includes(l));
  let edition = '';
  // Language packs an installer left beside the app (Windows, Mac, Linux, Tails, Live USB).
  let packs = [];
  const waiting = () => packs.filter((p) => !p.installed);
  const loadPacks = async () => {
    try { packs = native ? await native.invoke('bundled_packs') : []; } catch { packs = []; }
  };

  function packRows() {
    const byLang = new Map();
    for (const p of waiting()) byLang.set(p.lang, [...(byLang.get(p.lang) ?? []), p]);
    $('packBox').hidden = !byLang.size;
    $('packStatus').hidden = true;
    $('packChoices').replaceChildren(...byPriority([...byLang.keys()], langName).map((l) => [l, byLang.get(l)]).map(([l, ps]) => {
      const row = document.createElement('label');
      row.className = 'row check';
      const c = document.createElement('input');
      c.type = 'checkbox'; c.value = l;
      c.checked = ps.some((p) => p.chosen); // ticked already in the Windows setup
      const nb = ps.filter((p) => p.kind === 'bible').length;
      const nv = ps.length - nb;
      const parts = [nb && tn(nb, '{n} Bible', '{n} Bibles'), nv && tn(nv, '{n} voice', '{n} voices')].filter(Boolean).join(', ');
      const text = document.createElement('span');
      text.textContent = ` ${lead(l)} — ${parts} (${mb(ps.reduce((s, p) => s + p.size, 0))})`;
      row.append(c, text);
      return row;
    }));
  }

  /** Add the packs for the ticked languages. */
  async function installTicked() {
    const ls = [...$('packChoices').querySelectorAll('input:checked')].map((c) => c.value);
    const paths = waiting().filter((p) => ls.includes(p.lang)).map((p) => p.path);
    if (!paths.length) return true;
    const status = $('packStatus');
    status.hidden = false;
    status.className = 'hint';
    status.textContent = tn(paths.length, 'Adding {n} pack… voices are large, so this can take a minute.', 'Adding {n} packs… voices are large, so this can take a minute.');
    let r;
    try { r = await native.invoke('install_bundled', { paths }); } catch (err) {
      status.className = 'hint warn'; status.textContent = t('Not added: {list}', { list: err?.message ?? err }); return false;
    }
    await loadPacks();
    await added();
    if (r.failed.length) {
      status.className = 'hint warn';
      status.textContent = `${t('Added {n}.', { n: r.done.length })} ${t('Not added: {list}', { list: r.failed.map((f) => `${f.path.split(/[\\/]/).pop()}: ${f.error}`).join(' · ') })}`;
      return false;
    }
    toast(`✓ ${t('Added {names}.', { names: r.done.map((d) => d.title).join(', ') })}`);
    return true;
  }

  function summary() {
    const s = shown();
    $('langSummary').textContent = langs.length > 1
      ? t('{n} of {total} languages shown: {list}', { n: s.length, total: langs.length, list: s.map(langName).join(', ') })
      : '';
  }

  function openLangs(first = false) {
    packRows();
    list.replaceChildren(...byPriority(langs, langName).map((l) => {
      const row = document.createElement('label');
      row.className = 'row check';
      const c = document.createElement('input');
      c.type = 'checkbox'; c.value = l; c.checked = !prefs.hiddenLangs.includes(l);
      const text = document.createElement('span');
      const n = count(l);
      text.textContent = ` ${lead(l)} — ${tn(n, '{n} Bible', '{n} Bibles')}${size(l) ? ` (${mb(size(l))})` : ''}`;
      row.append(c, text);
      return row;
    }));
    $('langFirst').hidden = !first;
    dialog.showModal();
  }

  $('langAll').addEventListener('click', () => { for (const c of list.querySelectorAll('input')) c.checked = true; });
  $('langNone').addEventListener('click', () => { for (const c of list.querySelectorAll('input')) c.checked = false; });
  $('langSave').addEventListener('click', async (e) => {
    e.preventDefault();
    const keep = [...list.querySelectorAll('input:checked')].map((c) => c.value);
    if (!keep.length && !$('packChoices').querySelector('input:checked')) { toast(t('Choose at least one language.'), true); return; }
    $('langSave').disabled = true;
    const ok = await installTicked();
    $('langSave').disabled = false;
    if (!ok) return;
    prefs.hiddenLangs = langs.filter((l) => !keep.includes(l));
    prefs.langsChosen = true;
    savePrefs();
    dialog.close();
    summary();
    await reload();
  });
  dialog.addEventListener('close', () => {
    // Closed without saving at the start: show everything, and don't ask again.
    if (!prefs.langsChosen) { prefs.langsChosen = true; savePrefs(); }
  });
  $('setLangs').addEventListener('click', () => openLangs(false));
  const showRow = () => { $('langRow').hidden = langs.length < 2 && !waiting().length; };
  showRow();
  summary();
  const ready = loadPacks().then(showRow);

  // ---------- slim down (Android, Full International) ----------
  const slim = $('slimDialog');
  function openSlim() {
    const s = shown();
    const bibles = index.filter((p) => s.includes(p.lang) && !BASE.has(p.id));
    $('slimWhat').textContent = `${t('Languages: {list}.', { list: s.map(langName).join(', ') })} ${tn(bibles.length, '{n} Bible besides the six every edition has, and the voices for these languages.', '{n} Bibles besides the six every edition has, and the voices for these languages.')}`;
    $('slimStatus').hidden = true;
    slim.showModal();
  }
  $('slimGo').addEventListener('click', async (e) => {
    e.preventDefault();
    const s = shown();
    const bibles = index.filter((p) => s.includes(p.lang) && !BASE.has(p.id)).map((p) => p.file);
    const go = $('slimGo');
    const status = $('slimStatus');
    go.disabled = true;
    status.hidden = false;
    status.className = 'hint';
    status.textContent = t('Saving the files… voices are large, so this can take a minute.');
    try {
      const r = await native.invoke('export_for_lite', { bibles, langs: s, share: true });
      status.className = 'hint ok';
      status.textContent = r.files.length
        ? `✓ ${tn(r.files.length, '{n} file ({size}). In the share menu, choose “Save to Files” or a folder you can find again, then follow the steps below.', '{n} files ({size}). In the share menu, choose “Save to Files” or a folder you can find again, then follow the steps below.', { size: mb(r.bytes) })}`
        : t('Nothing to save: Lite already has the Bibles for these languages.');
    } catch (err) {
      status.className = 'hint warn';
      status.textContent = t('Not saved: {reason}', { reason: err?.message ?? err });
    } finally {
      go.disabled = false;
    }
  });
  $('setSlim').addEventListener('click', openSlim);

  native?.invoke('app_info').then((i) => {
    edition = i?.edition ?? '';
    $('slimRow').hidden = !(i?.platform === 'android' && edition === 'international');
  }).catch(() => {});

  return {
    /** First run: ask which languages to show, when the app has many. */
    askAtStart: async () => {
      await ready;
      if (prefs.langsChosen || !(langs.length > ASK_ABOVE || waiting().length)) return false;
      openLangs(true);
      return true;
    },
    openLangs,
  };
}
