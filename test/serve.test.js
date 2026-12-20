import { test } from 'node:test';
import assert from 'node:assert/strict';
import { fetchDaily } from '../tools/serve.js';
import { TorUnavailableError } from '../tools/tor-fetch.js';

const today = '2026-11-23';
const ok = (body) => ({ status: 200, body: Buffer.from(JSON.stringify(body)) });
const reading = { date: today, verses: [{ v: 1, text: 'x' }], reading: { book: 'JUD', chapter: 1, from: 1, to: 1 } };

test('tries relays in order through Tor and returns the first good answer', async () => {
  const asked = [];
  const get = async (url, opts) => {
    asked.push([url, opts.socks]);
    if (url.startsWith('https://a.example')) throw new Error('timeout');
    return ok(reading);
  };
  const cfg = { tor: { socks: '127.0.0.1:9050' }, relays: ['https://a.example/', 'http://b.onion'] };
  const r = await fetchDaily('demotest1', { cfg, get, today });
  assert.equal(r.status, 200);
  assert.deepEqual(asked, [['https://a.example/v1/daily/demotest1', '127.0.0.1:9050'], ['http://b.onion/v1/daily/demotest1', '127.0.0.1:9050']]);
});

test('fails closed with a clear message when Tor is down', async () => {
  const get = async () => { throw new TorUnavailableError('no tor'); };
  const r = await fetchDaily('demotest2', { cfg: { relays: ['https://a.example'] }, get, today });
  assert.equal(r.status, 503);
  assert.equal(r.body.tor, false);
  assert.match(r.body.error, /Tor is not running/);
});

test('rejects a relay answer for the wrong day, and reports missing config', async () => {
  const get = async () => ok({ ...reading, date: '2026-01-01' });
  const r = await fetchDaily('demotest3', { cfg: { relays: ['https://a.example'] }, get, today });
  assert.equal(r.status, 502);
  assert.equal((await fetchDaily('demotest4', { cfg: { relays: [] }, today })).status, 503);
});
