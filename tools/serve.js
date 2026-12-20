#!/usr/bin/env node
// Local server for the reader (ES modules need http://, not file://), plus the only route that
// touches the network: GET /relay/daily/<translation>, fetched from the configured relays
// through Tor. The page itself can't reach the internet (CSP connect-src 'self').
//   node tools/serve.js [--port 8080] [--host 127.0.0.1] [--config config.json] [--open]
import { createServer } from 'node:http';
import { readFile, stat } from 'node:fs/promises';
import { extname, join, normalize, resolve, sep } from 'node:path';
import { parseArgs } from 'node:util';
import { spawn } from 'node:child_process';
import { torGet, TorUnavailableError } from './tor-fetch.js';
import { utcDate } from '../app/js/daily.js';

const { values: a } = parseArgs({ options: {
  port: { type: 'string', default: '8080' }, host: { type: 'string', default: '127.0.0.1' },
  config: { type: 'string', default: resolve(import.meta.dirname, '../config.json') },
  open: { type: 'boolean', default: false },
} });
const ROOT = resolve(import.meta.dirname, '../app');
const TYPES = {
  '.html': 'text/html; charset=utf-8', '.js': 'text/javascript; charset=utf-8', '.css': 'text/css; charset=utf-8',
  '.json': 'application/json', '.webmanifest': 'application/manifest+json', '.svg': 'image/svg+xml',
  '.png': 'image/png', '.webp': 'image/webp', '.bsr': 'application/octet-stream',
};
const config = JSON.parse(await readFile(a.config, 'utf8'));
// Translations with a daily reading: those in LICENSED marked `daily` (none until permission).
const DAILY = new Set();
const dailyCache = new Map(); // translation -> {date, body}; holds only today's reading

/** Try each relay in order, through Tor. */
export async function fetchDaily(translation, { cfg = config, get = torGet, today = utcDate() } = {}) {
  const hit = dailyCache.get(translation);
  if (hit?.date === today) return { status: 200, body: hit.body };
  if (!cfg.relays?.length) return { status: 503, body: { error: 'No relay is configured for daily readings.' } };
  let lastError = 'unavailable';
  for (const relay of cfg.relays) {
    try {
      const res = await get(`${relay.replace(/\/+$/, '')}/v1/daily/${translation}`, { socks: cfg.tor?.socks ?? '127.0.0.1:9050' });
      if (res.status !== 200) { lastError = `relay answered ${res.status}`; continue; }
      const body = JSON.parse(res.body.toString('utf8'));
      if (!Array.isArray(body.verses) || body.date !== today) { lastError = 'relay sent an unexpected reply'; continue; }
      dailyCache.set(translation, { date: today, body });
      return { status: 200, body };
    } catch (e) {
      if (e instanceof TorUnavailableError) {
        return { status: 503, body: { error: 'Tor is not running, so nothing was sent. Start Tor and try again.', tor: false } };
      }
      lastError = e.message;
    }
  }
  return { status: 502, body: { error: `Could not reach a relay through Tor (${lastError}).` } };
}

function send(res, status, body, type = 'application/json; charset=utf-8') {
  res.writeHead(status, { 'content-type': type, 'cache-control': 'no-store', 'x-content-type-options': 'nosniff' });
  res.end(typeof body === 'string' || Buffer.isBuffer(body) ? body : JSON.stringify(body));
}

const server = createServer(async (req, res) => {
  try {
    const path = decodeURIComponent(new URL(req.url, 'http://x').pathname);
    const m = /^\/relay\/daily\/([a-z0-9]+)$/.exec(path);
    if (m) {
      if (!DAILY.has(m[1])) return send(res, 404, { error: 'unknown translation' });
      const r = await fetchDaily(m[1]);
      return send(res, r.status, r.body);
    }
    const file = normalize(join(ROOT, path));
    if (file !== ROOT && !file.startsWith(ROOT + sep)) return send(res, 403, 'Forbidden', 'text/plain');
    const target = (await stat(file)).isDirectory() ? join(file, 'index.html') : file;
    const body = await readFile(target);
    res.writeHead(200, { 'content-type': TYPES[extname(target)] ?? 'application/octet-stream', 'cache-control': 'no-cache' });
    res.end(body);
  } catch {
    send(res, 404, 'Not found', 'text/plain');
  }
});

if (process.argv[1] && resolve(process.argv[1]) === resolve(import.meta.filename)) {
  server.once('error', (e) => {
    console.error(e.code === 'EADDRINUSE' ? `Port ${a.port} is in use — is Bible Speed Reader already running? Try --port.` : e.message);
    process.exit(1);
  });
  server.listen(Number(a.port), a.host, () => {
    const url = `http://${a.host}:${a.port}/`;
    console.log(`Bible Speed Reader: ${url}`);
    if (a.open) spawn('xdg-open', [url], { stdio: 'ignore', detached: true }).on('error', () => {}).unref();
    console.log(config.relays?.length ? `Daily readings via ${config.relays.length} relay(s) over Tor (${config.tor?.socks})` : 'No relays configured: daily readings disabled.');
  });
}
