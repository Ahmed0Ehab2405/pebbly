// Native messaging host. stdout is reserved exclusively for length-prefixed JSON.
const fs = require('node:fs');
const path = require('node:path');
const http = require('node:http');
const STATES = Object.freeze({ working: ['run', 'ChatGPT is responding'], ended: ['done', 'ChatGPT response ended'], clear: ['clear', 'ChatGPT'] });

function activity(message) {
  if (!message || Object.keys(message).sort().join(',') !== 'state,tab,version' ||
      message.version !== 1 || !Number.isSafeInteger(message.tab) || message.tab < 0 ||
      !Object.hasOwn(STATES, message.state)) throw Error('invalid_message');
  const [state, title] = STATES[message.state];
  return {
    id: `chatgpt-${message.tab}`,
    body: { app: 'ChatGPT Bridge', title, state, icon: 'glyph:E8F2', accent: '#10A37F' }
  };
}

function discoveryPort(localAppData = process.env.LOCALAPPDATA) {
  try {
    const file = path.join(localAppData, 'Pebbly', 'api.json');
    if (fs.statSync(file).size > 4096) throw Error('large_discovery');
    const d = JSON.parse(fs.readFileSync(file, 'utf8'));
    if (d.name !== 'Pebbly' || d.api !== 1 || !Number.isInteger(d.port) || d.port < 1 || d.port > 65535)
      throw Error('invalid_discovery');
    // Never follow a URL supplied by a file or a browser message.
    return d.port;
  } catch { return null; }
}

function deliver(message, port = discoveryPort()) {
  const { id, body } = activity(message);
  if (!Number.isInteger(port) || port < 1 || port > 65535)
    return Promise.resolve({ ok: false, error: 'discovery_unavailable' });
  const payload = JSON.stringify(body);
  return new Promise(resolve => {
    const req = http.request({ hostname: '127.0.0.1', port, path: `/v1/activities/${id}`,
      method: 'PUT', agent: false, headers: { 'Content-Type': 'application/json',
        'Content-Length': Buffer.byteLength(payload), 'Connection': 'close' } }, res => {
      let bytes = 0;
      let raw = '';
      res.on('data', chunk => {
        bytes += chunk.length;
        if (bytes > 4096) { req.destroy(); resolve({ ok: false, error: 'invalid_reply' }); }
        else raw += chunk;
      });
      res.on('error', () => resolve({ ok: false, error: 'unavailable' }));
      res.on('end', () => {
        let ok = false;
        try { ok = res.statusCode === 200 && JSON.parse(raw).ok === true; } catch {}
        resolve({ ok, ...(ok ? {} : { error: 'pebbly_rejected', status: res.statusCode }) });
      });
    });
    // Covers connection and response, including Pebbly's 20 second permission prompt.
    const timer = setTimeout(() => req.destroy(), 25000);
    req.on('close', () => clearTimeout(timer));
    req.on('error', () => resolve({ ok: false, error: 'unavailable' }));
    req.end(payload);
  });
}

function frame(value) {
  const body = Buffer.from(JSON.stringify(value));
  const head = Buffer.alloc(4);
  head.writeUInt32LE(body.length);
  return Buffer.concat([head, body]);
}

function diagnose(port = discoveryPort()) {
  if (port === null) return Promise.resolve({ ok: false, error: 'discovery_unavailable' });
  return new Promise(resolve => {
    const req = http.get({ hostname: '127.0.0.1', port, path: '/v1', agent: false }, res => {
      let raw = '';
      res.on('data', chunk => {
        raw += chunk;
        if (raw.length > 4096) { req.destroy(); resolve({ ok: false, error: 'invalid_reply' }); }
      });
      res.on('error', () => resolve({ ok: false, error: 'unavailable' }));
      res.on('end', () => {
        try {
          const data = JSON.parse(raw);
          resolve(res.statusCode === 200 && data.name === 'Pebbly' && data.api === 1
            ? { ok: true } : { ok: false, error: 'not_pebbly' });
        } catch { resolve({ ok: false, error: 'invalid_reply' }); }
      });
    });
    const timer = setTimeout(() => req.destroy(), 3000);
    req.on('close', () => clearTimeout(timer));
    req.on('error', () => resolve({ ok: false, error: 'unavailable' }));
  });
}

function dispatch(message) {
  if (message && Object.keys(message).sort().join(',') === 'command,version' &&
      message.version === 1 && message.command === 'diagnose') return diagnose();
  return deliver(message);
}

function main(input = process.stdin) {
  if (!/^chrome-extension:\/\/[a-p]{32}\/$/.test(process.argv[2] || '')) process.exit(1);
  let buffer = Buffer.alloc(0);
  let handled = false;
  const timer = setTimeout(() => process.exit(1), 30000);
  const answer = value => {
    clearTimeout(timer);
    process.stdout.write(frame(value), () => process.exit(0));
  };
  input.on('data', chunk => {
    if (handled) return;
    if (buffer.length + chunk.length > 4100) { handled = true; answer({ ok: false, error: 'too_large' }); return; }
    buffer = Buffer.concat([buffer, chunk]);
    if (buffer.length < 4) return;
    const length = buffer.readUInt32LE(0);
    if (length > 4096 || length === 0) { handled = true; answer({ ok: false, error: 'too_large' }); return; }
    if (buffer.length < length + 4) return;
    handled = true;
    try {
      const message = JSON.parse(buffer.subarray(4, length + 4).toString('utf8'));
      Promise.resolve(dispatch(message)).then(answer).catch(() => answer({ ok: false, error: 'invalid_message' }));
    } catch { answer({ ok: false, error: 'invalid_message' }); }
  });
  input.on('end', () => { if (!handled) answer({ ok: false, error: 'truncated' }); });
}
if (require.main === module) main();
module.exports = { activity, discoveryPort, deliver, frame, diagnose, main };
