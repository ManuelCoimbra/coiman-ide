// Coiman's WebSocket client for Node (22 or later), given to it on its standard input. It
// connects to the one address in COIMAN_WS, sends the files that appear in the outbox folder (and
// deletes each), and prints what happens, one JSON object a line.
const fs = require('fs');
const path = require('path');
const given = JSON.parse(process.env.COIMAN_WS);
delete process.env.COIMAN_WS;

const say = (o) => process.stdout.write(JSON.stringify({ at: Date.now(), ...o }) + '\n');
process.stdout.on('error', () => process.exit(1)); // Coiman is gone.
if (typeof WebSocket === 'undefined') {
  say({ t: 'unfit', why: `Node ${process.versions.node} has no WebSocket (22 and later do)` });
  process.exit(3);
}
// A secret is put in here, from the environment: it never lies in the outbox.
const fill = (s) => s.replace(/\{\{\$processEnv\s+%?(\w+)\s*\}\}/g, (all, n) => process.env[n] ?? all);
const TEXT = 65536, BYTES = 2048, A_SECOND = 100;
let ws, opened = false, closing = false, shown = 0, skipped = 0;
let timer, second, limit;
const end = (code) => {
  clearInterval(timer);
  clearInterval(second);
  clearTimeout(limit);
  setTimeout(() => process.exit(code), 50);
};
try {
  ws = new WebSocket(given.url, { protocols: given.protocols, headers: Object.fromEntries(given.headers) });
} catch (e) {
  say({ t: 'error', why: e.message });
  process.exit(1);
}
ws.binaryType = 'arraybuffer';
limit = setTimeout(() => {
  if (!opened) {
    say({ t: 'error', why: 'The server did not answer in 15 seconds' });
    end(1);
  }
}, 15000);
ws.onopen = () => {
  opened = true;
  say({ t: 'open', protocol: ws.protocol });
};
ws.onerror = (e) => {
  let why = e.error || {};
  while (why.cause) why = why.cause;
  say({ t: 'error', why: why.message || why.code || e.message || 'The connection failed' });
};
ws.onclose = (e) => {
  if (skipped) say({ t: 'skipped', n: skipped });
  say({ t: 'close', code: e.code, reason: e.reason });
  end(0);
};
ws.onmessage = (e) => {
  if (++shown > A_SECOND) return void skipped++;
  if (typeof e.data === 'string') {
    say({ t: 'in', size: Buffer.byteLength(e.data), data: e.data.slice(0, TEXT) });
  } else {
    const b = Buffer.from(e.data);
    say({ t: 'in', size: b.length, hex: b.subarray(0, BYTES).toString('hex') });
  }
};
second = setInterval(() => {
  if (skipped) say({ t: 'skipped', n: skipped });
  shown = skipped = 0;
}, 1000);
timer = setInterval(() => {
  let names;
  try {
    names = fs.readdirSync(given.outbox).filter((n) => n.endsWith('.json')).sort();
  } catch {
    names = null; // The folder is gone: so is the panel.
  }
  if (!names) {
    if (!closing) ws.close();
    closing = true;
    setTimeout(() => process.exit(0), 1000);
    return;
  }
  for (const n of names) {
    const file = path.join(given.outbox, n);
    let m;
    try {
      m = JSON.parse(fs.readFileSync(file, 'utf8'));
      fs.unlinkSync(file);
    } catch {
      return; // Not all there yet.
    }
    if (m.close) {
      closing = true;
      ws.close(1000);
      setTimeout(() => {
        say({ t: 'close', code: 1006, reason: 'the server did not answer the close' });
        end(0);
      }, 3000).unref();
    } else if (ws.readyState === 1) {
      const data = m.hex === undefined ? fill(m.text) : Buffer.from(m.hex, 'hex');
      ws.send(data);
      say({ t: 'out', size: Buffer.byteLength(data), id: m.id });
    } else {
      say({ t: 'unsent', id: m.id });
    }
  }
}, 40);
