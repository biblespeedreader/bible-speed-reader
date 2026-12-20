import { test } from 'node:test';
import assert from 'node:assert/strict';
import net from 'node:net';
import http from 'node:http';
import { torGet, TorUnavailableError } from '../tools/tor-fetch.js';

/** A tiny SOCKS5 server that records what it was asked and forwards to a local HTTP server. */
async function fakeTor(targetPort) {
  const seen = [];
  const server = net.createServer((c) => {
    let stage = 0, buf = Buffer.alloc(0);
    c.on('data', function onData(d) {
      buf = Buffer.concat([buf, d]);
      if (stage === 0 && buf.length >= 3) { seen.push({ methods: [...buf.subarray(2, 2 + buf[1])] }); buf = buf.subarray(2 + buf[1]); c.write(Buffer.from([5, 2])); stage = 1; }
      if (stage === 1 && buf.length >= 2 && buf.length >= 3 + buf[1] && buf.length >= 3 + buf[1] + buf[2 + buf[1]]) {
        const ul = buf[1], pl = buf[2 + ul];
        seen.at(-1).user = buf.subarray(2, 2 + ul).toString();
        buf = buf.subarray(3 + ul + pl); c.write(Buffer.from([1, 0])); stage = 2;
      }
      if (stage === 2 && buf.length >= 5 && buf.length >= 7 + buf[4]) {
        seen.at(-1).atyp = buf[3];
        seen.at(-1).host = buf.subarray(5, 5 + buf[4]).toString();
        seen.at(-1).port = buf.readUInt16BE(5 + buf[4]);
        buf = buf.subarray(7 + buf[4]);
        c.removeListener('data', onData);
        const up = net.connect(targetPort, '127.0.0.1', () => {
          c.write(Buffer.from([5, 0, 0, 1, 0, 0, 0, 0, 0, 0]));
          if (buf.length) up.write(buf);
          c.pipe(up).pipe(c);
        });
      }
    });
  });
  await new Promise((r) => server.listen(0, '127.0.0.1', r));
  return { seen, port: server.address().port, close: () => server.close() };
}

test('fetches through SOCKS5 with the hostname unresolved and isolated credentials', async () => {
  const web = http.createServer((q, s) => { s.setHeader('content-type', 'application/json'); s.end(JSON.stringify({ path: q.url, ua: q.headers['user-agent'] })); });
  await new Promise((r) => web.listen(0, '127.0.0.1', r));
  const tor = await fakeTor(web.address().port);
  try {
    const onion = 'http://abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyz23.onion/v1/daily/demo';
    const r1 = await torGet(onion, { socks: `127.0.0.1:${tor.port}` });
    const r2 = await torGet(onion, { socks: `127.0.0.1:${tor.port}` });
    assert.equal(r1.status, 200);
    assert.deepEqual(JSON.parse(r1.body), { path: '/v1/daily/demo', ua: 'Mozilla/5.0' });
    assert.equal(tor.seen[0].atyp, 3, 'hostname must be sent to Tor, not resolved locally');
    assert.equal(tor.seen[0].host, new URL(onion).hostname);
    assert.equal(tor.seen[0].port, 80);
    assert.deepEqual(tor.seen[0].methods, [2]);
    assert.notEqual(tor.seen[0].user, tor.seen[1].user, 'each request gets its own circuit');
  } finally { tor.close(); web.close(); }
});

test('fails closed when Tor is not running', async () => {
  const probe = net.createServer(); await new Promise((r) => probe.listen(0, '127.0.0.1', r));
  const port = probe.address().port; probe.close();
  await assert.rejects(torGet('https://example.org/', { socks: `127.0.0.1:${port}` }), TorUnavailableError);
});

test('refuses plain http to the clear web', async () => {
  await assert.rejects(torGet('http://example.org/'), /Only https/);
});
