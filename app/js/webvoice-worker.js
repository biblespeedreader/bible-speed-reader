// The app's voices in a browser (the regular website only; see webvoice.js). A module worker, so
// making speech never holds up the page.
//
// The text side is the app's own code built as WebAssembly (rust/crates/bsr-webvoice: eSpeak NG
// pronunciation, the pieces of a verse, Kokoro tokens and voice blends, Piper phoneme ids,
// trimming, word times). The models are the app's files, run here by ONNX Runtime Web. Nothing is
// sent anywhere: the voice files are downloaded from this website once, checked against their
// SHA-256, and kept in the browser's cache.
//
// Messages in: {id, op: 'init', base} | {id, op: 'pieces', lang, text}
//              | {id, op: 'make', job, ahead, engine, piece}  (engine: {kind: 'kokoro', recipe, british,
//                  speed} or {kind: 'piper', voice, lengthScale}; job: the verse it's for)
//              | {id, op: 'kept', lang, voice}  (are the voice's files already in the browser?)
//              | {id, op: 'warm', lang, engine}  (load the voice and make one word, unheard)
//              | {id, op: 'export'} | {id, op: 'import', list: [{name, bytes}]}  (the onion and I2P
//                  sites: the voice saved with, and loaded from, the settings file)
//              | {op: 'cancel', upTo, all}  (skip the waiting pieces of verses up to `upTo`; `all`:
//                  also the next verse's piece made ahead)
// Pieces are made one at a time, in order; a cancelled one answers {skipped: true}.
// Messages out: {id, ok, result} | {id, ok: false, error} | {op: 'progress', what, done, total}

let base = '';
let ort = null;
let wasm = null;
/** voices.json, and models/index.json ({file: {size, sha256, parts: [names]}}). */
let manifest = null;
let files = null;
const sessions = new Map();
const CACHE = 'bsr-voices-v1';
/** false on the onion and I2P sites: nothing is kept (no Cache API, no HTTP cache); the voice is
 *  downloaded again each visit and is gone when the page closes. */
let persist = true;
/** fetch() that, when nothing may be kept, bypasses the browser's HTTP cache too. */
const get = (url) => fetch(url, persist ? {} : { cache: 'no-store' });
/** The onion and I2P sites: the voice files got this visit (to save with the settings, if the
 *  reader asks), and those loaded from a settings file. Memory only, gone when the page closes. */
const visitFiles = new Map();

const enc = new TextEncoder();
const dec = new TextDecoder();

function call(req) {
  const bytes = enc.encode(JSON.stringify(req));
  const p = wasm.bsr_alloc(bytes.length);
  new Uint8Array(wasm.memory.buffer, p, bytes.length).set(bytes);
  const r = wasm.bsr_call(p, bytes.length);
  wasm.bsr_free(p, bytes.length);
  const ptr = Number(r >> 32n), len = Number(r & 0xffffffffn);
  const answer = JSON.parse(dec.decode(new Uint8Array(wasm.memory.buffer, ptr, len)));
  if (answer && typeof answer === 'object' && !Array.isArray(answer) && answer.error) throw new Error(answer.error);
  return answer;
}

const hex = (buf) => [...new Uint8Array(buf)].map((b) => b.toString(16).padStart(2, '0')).join('');

/** A voice file: from the cache, or downloaded in parts and checked against its SHA-256. */
async function file(name) {
  const f = files[name];
  if (!f) throw new Error(`The voice file ${name} isn't on this website.`);
  const key = new URL(`models/${f.sha256}`, base).href;
  if (visitFiles.has(name)) return visitFiles.get(name);
  const cache = persist ? await caches.open(CACHE).catch(() => null) : null;
  const hit = await cache?.match(key);
  if (hit) return new Uint8Array(await hit.arrayBuffer());
  const out = new Uint8Array(f.size);
  let at = 0;
  for (const part of f.parts) {
    const res = await get(new URL(`models/${part}`, base));
    if (!res.ok) throw new Error(`Couldn't download the voice (${res.status}).`);
    const reader = res.body.getReader();
    for (;;) {
      const { done, value } = await reader.read();
      if (done) break;
      if (at + value.length > f.size) throw new Error('The voice download is the wrong size.');
      out.set(value, at);
      at += value.length;
      postMessage({ op: 'progress', what: name, done: at, total: f.size });
    }
  }
  if (at !== f.size || hex(await crypto.subtle.digest('SHA-256', out)) !== f.sha256) {
    throw new Error('The voice download is damaged or was changed: it was not used.');
  }
  await cache?.put(key, new Response(out)).catch(() => {});
  if (!persist) {
    // Kept for "save with the settings": only the latest voice model (the small files all stay).
    if (name.endsWith('.onnx')) for (const k of [...visitFiles.keys()]) if (k.endsWith('.onnx') && k !== name) visitFiles.delete(k);
    visitFiles.set(name, out);
  }
  return out;
}

async function init(b, keep = true) {
  base = b;
  persist = keep !== false;
  ort = await import(new URL('ort/ort.wasm.min.mjs', base).href);
  ort.env.wasm.wasmPaths = new URL('ort/', base).href;
  // Threads need a cross-origin isolated page (the website's _headers file sets it up).
  ort.env.wasm.numThreads = self.crossOriginIsolated ? Math.max(1, Math.min(4, (navigator.hardwareConcurrency || 2) - 1)) : 1;
  const { WASI, File, OpenFile, PreopenDirectory, ConsoleStdout } = await import(new URL('wasi/index.js', base).href);
  const quiet = new ConsoleStdout(() => {});
  const wasi = new WASI([], [], [new OpenFile(new File([])), quiet, quiet, new PreopenDirectory('/data', new Map())], { debug: false });
  const [mod, man, idx] = await Promise.all([
    WebAssembly.compileStreaming(get(new URL('bsr_webvoice.wasm', base))),
    get(new URL('voices.json', base)).then((r) => r.json()),
    get(new URL('models/index.json', base)).then((r) => r.json()),
  ]);
  const inst = await WebAssembly.instantiate(mod, { wasi_snapshot_preview1: wasi.wasiImport });
  wasi.initialize(inst);
  wasm = inst.exports;
  manifest = man;
  files = idx;
  if (wasm.bsr_init() !== 0) throw new Error('Couldn\'t start the pronunciation engine.');
  return true;
}

/** Voice models kept loaded: the one in use and the one before it (efficiency audit 2026-12-28:
 *  every voice tried stayed in memory, 63-92 MB each). An older one is released, and loaded again
 *  if it's chosen again. */
const KEEP_SESSIONS = 2;
async function session(name) {
  if (sessions.has(name)) {
    const p = sessions.get(name);
    sessions.delete(name); // most recently used last
    sessions.set(name, p);
    return p;
  }
  const p = (async () => ort.InferenceSession.create(await file(name), { executionProviders: ['wasm'] }))();
  sessions.set(name, p);
  p.catch(() => { if (sessions.get(name) === p) sessions.delete(name); });
  while (sessions.size > KEEP_SESSIONS) {
    const [old, q] = sessions.entries().next().value;
    sessions.delete(old);
    if (old === manifest?.english?.model) kokoroReady = null; // its session is gone: start again if needed
    q.then((x) => x.release?.()).catch(() => {});
  }
  return p;
}

let kokoroReady = null;
function kokoro() {
  kokoroReady ??= (async () => {
    const voices = await file(manifest.english.voices);
    const p = wasm.bsr_alloc(voices.length);
    new Uint8Array(wasm.memory.buffer, p, voices.length).set(voices);
    const r = wasm.bsr_load_voices(p, voices.length);
    wasm.bsr_free(p, voices.length);
    if (r !== 0) throw new Error('The English voice tables are damaged.');
    return session(manifest.english.model);
  })();
  kokoroReady.catch(() => { kokoroReady = null; });
  return kokoroReady;
}

const piperConfigs = new Map();
async function piper(voice) {
  const p = manifest.piper.find((v) => v.id === voice);
  if (!p) throw new Error('Unknown voice.');
  if (!piperConfigs.has(voice)) {
    const json = dec.decode(await file(p.config));
    piperConfigs.set(voice, call({ op: 'piper_config', id: voice, json }));
  }
  return { s: await session(p.model), c: piperConfigs.get(voice) };
}

/** Trim the near-silence at both ends, as the app does. */
function trim(audio) {
  const p = wasm.bsr_alloc(audio.length * 4);
  new Float32Array(wasm.memory.buffer, p, audio.length).set(audio);
  const r = wasm.bsr_trim(p, audio.length);
  wasm.bsr_free(p, audio.length * 4);
  return audio.slice(Number(r >> 32n), Number(r & 0xffffffffn));
}

/** One piece's sound: {samples, sampleRate, ms}. */
async function make(engine, piece) {
  let audio, sampleRate;
  if (engine.kind === 'kokoro') {
    const s = await kokoro();
    const { tokens, style } = call({ op: 'kokoro', say: piece.say, british: engine.british, recipe: engine.recipe });
    if (!tokens.length) return { samples: new Float32Array(0), sampleRate: 24000 };
    const ids = BigInt64Array.from([0, ...tokens, 0], BigInt);
    const out = await s.run({
      tokens: new ort.Tensor('int64', ids, [1, ids.length]),
      style: new ort.Tensor('float32', Float32Array.from(style), [1, style.length]),
      speed: new ort.Tensor('float32', Float32Array.of(Math.min(2, Math.max(0.5, engine.speed))), [1]),
    });
    audio = out.audio.data;
    sampleRate = 24000;
  } else {
    const { s, c } = await piper(engine.voice);
    const { ids } = call({ op: 'piper', id: engine.voice, say: piece.say });
    if (ids.length <= 3) return { samples: new Float32Array(0), sampleRate: c.sampleRate };
    const out = await s.run({
      input: new ort.Tensor('int64', BigInt64Array.from(ids, BigInt), [1, ids.length]),
      input_lengths: new ort.Tensor('int64', BigInt64Array.of(BigInt(ids.length)), [1]),
      scales: new ort.Tensor('float32', Float32Array.of(c.noiseScale, Math.min(4, Math.max(0.3, engine.lengthScale)), c.noiseW), [3]),
    });
    audio = out.output.data;
    sampleRate = c.sampleRate;
  }
  return { samples: trim(audio), sampleRate };
}

/** Voice files from a settings file: each used only if it's exactly this website's file (size and
 *  SHA-256 in models/index.json); any other is ignored (and downloaded as usual). How many were used. */
async function importFiles(list) {
  let used = 0;
  for (const x of Array.isArray(list) ? list : []) {
    const f = files[x?.name];
    const bytes = x?.bytes instanceof ArrayBuffer ? new Uint8Array(x.bytes) : x?.bytes;
    if (!f || !(bytes instanceof Uint8Array) || bytes.length !== f.size) continue;
    if (hex(await crypto.subtle.digest('SHA-256', bytes)) !== f.sha256) continue;
    visitFiles.set(x.name, bytes);
    used++;
  }
  return used;
}

/** Is this voice's every file already kept in the browser (nothing would be downloaded)? */
async function kept(lang, voice) {
  if (!persist) return false;
  const p = lang === 'en' ? null : manifest.piper.find((v) => v.id === voice);
  const names = lang === 'en' ? [manifest.english.voices, manifest.english.model] : p ? [p.config, p.model] : [];
  if (!names.length) return false;
  const cache = await caches.open(CACHE).catch(() => null);
  if (!cache) return false;
  for (const n of names) {
    const f = files[n];
    if (!f || !(await cache.match(new URL(`models/${f.sha256}`, base).href))) return false;
  }
  return true;
}

/** Warm-up (the regular website): load the voice and make one short word, unheard, so the
 *  first verse starts without the model's first-run delay. In the queue, so it never delays a verse. */
const WARM_WORD = { en: 'Amen.', he: 'אָמֵן', grc: 'ἀμήν' };
function warm(lang, engine) {
  const job = queue.then(async () => {
    const [piece] = call({ op: 'pieces', lang, text: WARM_WORD[lang] ?? 'Amen' });
    if (piece) await make(engine, piece); else if (lang === 'en') await kokoro(); else await piper(engine.voice);
    return true;
  });
  queue = job.catch(() => {});
  return job;
}

/** Pieces are made one after another (the model runs one at a time). */
let queue = Promise.resolve();
let cancelledUpTo = 0;
let cancelledAllUpTo = 0;

onmessage = async ({ data: m }) => {
  if (m.op === 'cancel') {
    cancelledUpTo = Math.max(cancelledUpTo, m.upTo);
    if (m.all) cancelledAllUpTo = Math.max(cancelledAllUpTo, m.upTo);
    return;
  }
  if (m.op === 'make') {
    queue = queue.then(async () => {
      if (m.job <= cancelledAllUpTo || (!m.ahead && m.job <= cancelledUpTo)) {
        postMessage({ id: m.id, ok: true, result: { skipped: true } });
        return;
      }
      try {
        const result = await make(m.engine, m.piece);
        postMessage({ id: m.id, ok: true, result }, [result.samples.buffer]);
      } catch (e) {
        postMessage({ id: m.id, ok: false, error: e?.message ?? String(e) });
      }
    });
    return;
  }
  try {
    let result;
    if (m.op === 'init') result = await init(m.base, m.persist);
    else if (m.op === 'pieces') result = call({ op: 'pieces', lang: m.lang, text: m.text });
    else if (m.op === 'times') result = call({ op: 'times', ms: m.ms, words: m.words });
    else if (m.op === 'load') result = m.lang === 'en' ? !!(await kokoro()) : !!(await piper(m.voice));
    else if (m.op === 'kept') result = await kept(m.lang, m.voice);
    else if (m.op === 'export') result = [...visitFiles].map(([name, bytes]) => ({ name, bytes }));
    else if (m.op === 'import') result = await importFiles(m.list);
    else if (m.op === 'warm') result = await warm(m.lang, m.engine);
    else throw new Error(`unknown request ${m.op}`);
    postMessage({ id: m.id, ok: true, result });
  } catch (e) {
    postMessage({ id: m.id, ok: false, error: e?.message ?? String(e) });
  }
};
