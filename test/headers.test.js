import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

// The web headers must keep the app's own content security policy (plus frame blocking).
test('web _headers match the app CSP and block framing', () => {
  const headers = readFileSync(new URL('../packaging/web/_headers', import.meta.url), 'utf8');
  const conf = JSON.parse(readFileSync(new URL('../rust/crates/bsr-app/tauri.conf.json', import.meta.url), 'utf8'));
  const csp = /^ +Content-Security-Policy: (.+)$/m.exec(headers)[1];
  const rules = (s) => new Map(s.split(';').map((r) => r.trim().split(/\s+/)).filter((r) => r[0]).map(([k, ...v]) => [k, v.join(' ')]));
  const web = rules(csp);
  for (const [k, v] of rules(conf.app.security.csp)) {
    if (k === 'connect-src') continue; // the app also allows its IPC channel
    assert.equal(web.get(k), v, k);
  }
  assert.equal(web.get('frame-ancestors'), "'none'");
  for (const h of ['Strict-Transport-Security', 'X-Content-Type-Options: nosniff', 'Referrer-Policy: no-referrer', 'Permissions-Policy', 'X-Frame-Options: DENY']) assert.ok(headers.includes(h), h);
});
