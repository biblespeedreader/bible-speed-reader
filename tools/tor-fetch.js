// Minimal HTTP(S) GET over Tor's SOCKS5 port, with no dependencies.
//
// * The hostname is sent to Tor unresolved (SOCKS5 "domain" address), so DNS never leaks
//   outside Tor and .onion addresses work.
// * Each request uses random SOCKS credentials; Tor puts differently-authenticated streams on
//   different circuits (IsolateSOCKSAuth, on by default), so requests can't be linked by exit.
// * Fails closed: if Tor isn't reachable this throws TorUnavailableError — it never falls back
//   to a direct connection.
import net from 'node:net';
import tls from 'node:tls';
import http from 'node:http';
import { randomBytes } from 'node:crypto';

export class TorUnavailableError extends Error {}

const SOCKS_ERRORS = {
  1: 'general failure', 2: 'not allowed by ruleset', 3: 'network unreachable', 4: 'host unreachable',
  5: 'connection refused', 6: 'TTL expired', 7: 'command not supported', 8: 'address type not supported',
};

/** Read exactly n bytes from a socket (small helper for the handshake). */
function reader(sock) {
  let buf = Buffer.alloc(0);
  let want = null;
  sock.on('data', (d) => { buf = Buffer.concat([buf, d]); pump(); });
  sock.on('error', (e) => want?.reject(e));
  sock.on('close', () => want?.reject(new Error('SOCKS connection closed')));
  function pump() {
    if (want && buf.length >= want.n) {
      const out = buf.subarray(0, want.n);
      buf = buf.subarray(want.n);
      const w = want; want = null; w.resolve(out);
    }
  }
  return {
    read: (n) => new Promise((resolve, reject) => { want = { n, resolve, reject }; pump(); }),
    detach: () => { sock.removeAllListeners('data'); sock.removeAllListeners('close'); sock.removeAllListeners('error'); return buf; },
  };
}

/** Open a TCP stream to host:port through a SOCKS5 proxy. */
export async function socksConnect({ socksHost = '127.0.0.1', socksPort = 9050, host, port, isolate = true, timeoutMs = 60_000 }) {
  const sock = await new Promise((resolve, reject) => {
    const s = net.connect({ host: socksHost, port: socksPort });
    s.once('connect', () => { s.removeListener('error', reject); resolve(s); });
    s.once('error', (e) => reject(new TorUnavailableError(`Tor is not reachable at ${socksHost}:${socksPort} (${e.code ?? e.message})`)));
  });
  sock.setTimeout(timeoutMs, () => sock.destroy(new Error('Tor connection timed out')));
  const r = reader(sock);
  try {
    sock.write(Buffer.from([5, 1, isolate ? 2 : 0]));
    const [ver, method] = await r.read(2);
    if (ver !== 5) throw new TorUnavailableError('Not a SOCKS5 proxy');
    if (method === 2) {
      const u = Buffer.from(randomBytes(8).toString('hex'));
      const p = Buffer.from(randomBytes(8).toString('hex'));
      sock.write(Buffer.concat([Buffer.from([1, u.length]), u, Buffer.from([p.length]), p]));
      const [, status] = await r.read(2);
      if (status !== 0) throw new Error('SOCKS authentication rejected');
    } else if (method !== 0) {
      throw new Error('SOCKS proxy offers no usable auth method');
    }
    const h = Buffer.from(host);
    if (h.length > 255) throw new Error('hostname too long');
    sock.write(Buffer.concat([Buffer.from([5, 1, 0, 3, h.length]), h, Buffer.from([port >> 8, port & 255])]));
    const [, rep, , atyp] = await r.read(4);
    if (rep !== 0) throw new Error(`Tor could not connect to ${host}: ${SOCKS_ERRORS[rep] ?? `error ${rep}`}`);
    const addrLen = atyp === 1 ? 4 : atyp === 4 ? 16 : (await r.read(1))[0];
    await r.read(addrLen + 2);
  } catch (e) {
    sock.destroy();
    throw e;
  }
  const leftover = r.detach();
  if (leftover.length) sock.unshift(leftover);
  return sock;
}

/**
 * GET a URL through Tor. Returns {status, headers, body:Buffer}.
 * @param {string} url  http(s):// URL; .onion hosts are fine
 */
export async function torGet(url, { socks = '127.0.0.1:9050', timeoutMs = 60_000, maxBytes = 1 << 20, headers = {} } = {}) {
  const u = new URL(url);
  if (u.protocol !== 'https:' && !(u.protocol === 'http:' && u.hostname.endsWith('.onion'))) {
    throw new Error('Only https:// or http://*.onion URLs are allowed over Tor');
  }
  const [socksHost, socksPort] = socks.split(':');
  const port = Number(u.port || (u.protocol === 'https:' ? 443 : 80));
  let sock = await socksConnect({ socksHost, socksPort: Number(socksPort), host: u.hostname, port, timeoutMs });
  if (u.protocol === 'https:') {
    sock = await new Promise((resolve, reject) => {
      const t = tls.connect({ socket: sock, servername: u.hostname, ALPNProtocols: ['http/1.1'] });
      t.once('secureConnect', () => resolve(t));
      t.once('error', reject);
    });
  }
  return new Promise((resolve, reject) => {
    const req = http.request({
      // No `agent` option: Node only honours createConnection when no agent is involved. Passing
      // `agent: false` silently creates a fresh Agent that connects DIRECTLY (and resolves DNS).
      method: 'GET', host: u.hostname, path: u.pathname + u.search,
      createConnection: () => sock,
      // A generic UA, no cookies, no referrer: nothing that identifies the user or the device.
      headers: { 'user-agent': 'Mozilla/5.0', accept: 'application/json', connection: 'close', ...headers },
      timeout: timeoutMs,
    }, (res) => {
      const chunks = [];
      let size = 0;
      res.on('data', (c) => {
        size += c.length;
        if (size > maxBytes) { req.destroy(new Error('response too large')); return; }
        chunks.push(c);
      });
      res.on('end', () => resolve({ status: res.statusCode, headers: res.headers, body: Buffer.concat(chunks) }));
      res.on('error', reject);
    });
    req.on('timeout', () => req.destroy(new Error('request timed out')));
    req.on('error', reject);
    req.end();
  });
}
