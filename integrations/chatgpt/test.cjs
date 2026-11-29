const { test } = require('node:test');
const assert = require('node:assert/strict');
const http = require('node:http');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const { spawn } = require('node:child_process');
const { activity, discoveryPort, deliver, frame, diagnose } = require('./host.cjs');
const Detector = require('./extension/detector.js');
const msg = state => ({ version: 1, tab: 42, state });

test('detector debounces disappearance, never announces idle on initial load', () => {
  const d = new Detector();
  assert.equal(d.sample(false, 0), null);
  assert.equal(d.sample(true, 100), 'working');
  assert.equal(d.sample(false, 200), null);
  assert.equal(d.sample(true, 300), null);
  assert.equal(d.sample(false, 400), null);
  assert.equal(d.sample(false, 2399), null);
  assert.equal(d.sample(false, 2400), 'ended');
  assert.equal(d.sample(false, 5000), null);
  assert.equal(d.sample(true, 6000), 'working');
  d.reset();
  assert.equal(d.sample(false, 9000), null);
});

test('native boundary rejects arbitrary content and unsupported states', () => {
  for (const bad of [null, {}, { ...msg('working'), tab: -1 }, { ...msg('working'), tab: 1.5 },
    { ...msg('working'), version: 2 }, msg('approval'), msg('__proto__'),
    { ...msg('working'), text: 'private chat' }, { ...msg('ended'), url: 'https://evil.test' }])
    assert.throws(() => activity(bad));
  assert.equal(activity(msg('ended')).body.title, 'ChatGPT response ended');
  assert.equal(activity(msg('working')).body.state, 'run');
  assert.equal(activity(msg('clear')).body.state, 'clear');
});

test('discovery never trusts remote URLs or invalid ports', () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'pebbly-test-'));
  try {
    fs.mkdirSync(path.join(dir, 'Pebbly'));
    const file = path.join(dir, 'Pebbly', 'api.json');
    fs.writeFileSync(file, JSON.stringify({ name: 'Pebbly', api: 1, port: 34567, url: 'https://evil.test' }));
    assert.equal(discoveryPort(dir), 34567);
    for (const port of [0, 65536, '34567', -2]) {
      fs.writeFileSync(file, JSON.stringify({ name: 'Pebbly', api: 1, port }));
      assert.equal(discoveryPort(dir), null);
    }
    fs.writeFileSync(file, 'broken');
    assert.equal(discoveryPort(dir), null);
    fs.unlinkSync(file);
    assert.equal(discoveryPort(dir), null);
  } finally { fs.rmSync(dir, { recursive: true }); }
});

test('unavailable discovery fails closed without making an HTTP request', async () => {
  const original = http.request;
  let requests = 0;
  http.request = () => { requests++; throw Error('must not send'); };
  try {
    assert.deepEqual(await deliver(msg('working'), null), { ok: false, error: 'discovery_unavailable' });
    assert.equal(requests, 0);
  } finally { http.request = original; }
});

test('diagnostics checks Pebbly identity with GET only and fails without discovery', async t => {
  let valid = true;
  const requests = [];
  const server = http.createServer((req, res) => {
    requests.push([req.method, req.url]);
    res.setHeader('Content-Type', 'application/json');
    res.end(JSON.stringify(valid ? { name: 'Pebbly', api: 1 } : { name: 'Other', api: 1 }));
  });
  await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
  t.after(() => server.close());
  assert.deepEqual(await diagnose(server.address().port), { ok: true });
  valid = false;
  assert.equal((await diagnose(server.address().port)).error, 'not_pebbly');
  assert.deepEqual(requests, [['GET', '/v1'], ['GET', '/v1']]);
  assert.equal((await diagnose(null)).error, 'discovery_unavailable');
});

test('HTTP transport sends only fixed labels, no browser headers, and exposes rejection', async t => {
  let status = 200;
  const received = [];
  const server = http.createServer((req, res) => {
    let raw = '';
    req.on('data', chunk => { raw += chunk; });
    req.on('end', () => {
      received.push({ method: req.method, url: req.url, headers: req.headers, body: JSON.parse(raw) });
      res.writeHead(status, { 'Content-Type': 'application/json' });
      res.end(JSON.stringify({ ok: status === 200 }));
    });
  });
  await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
  t.after(() => server.close());
  const port = server.address().port;
  assert.deepEqual(await deliver(msg('working'), port), { ok: true });
  const r = received[0];
  assert.equal(r.method, 'PUT');
  assert.equal(r.url, '/v1/activities/chatgpt-42');
  for (const h of ['origin', 'sec-fetch-site', 'sec-fetch-dest']) assert.equal(r.headers[h], undefined);
  assert.deepEqual(r.body, activity(msg('working')).body);
  for (status of [202, 403, 429, 503]) {
    const result = await deliver(msg('ended'), port);
    assert.equal(result.ok, false);
    assert.equal(result.status, status);
  }
});

function native(chunks, origin = `chrome-extension://${'a'.repeat(32)}/`, synchronized = false) {
  return new Promise((resolve, reject) => {
    const child = spawn(process.execPath, [path.join(__dirname, synchronized ? 'test-fragment-child.cjs' : 'host.cjs'), origin],
      { stdio: synchronized ? ['pipe', 'pipe', 'pipe', 'ipc'] : ['pipe', 'pipe', 'pipe'] });
    const output = [];
    child.stdout.on('data', chunk => output.push(chunk));
    child.on('error', reject);
    child.on('exit', code => resolve({ code, data: Buffer.concat(output) }));
    child.stdin.on('error', () => {});
    if (synchronized) {
      let next = 0;
      const writeNext = () => {
        if (next < chunks.length) child.send({ bytes: [...chunks[next++]] });
        else child.send({ end: true });
      };
      child.on('message', message => { assert.ok(message.consumed > 0); writeNext(); });
      writeNext();
    } else {
      for (const chunk of chunks) child.stdin.write(chunk);
      child.stdin.end();
    }
  });
}
test('native process handles framing, malformed JSON, bounds and invalid origins', async () => {
  const input = frame({ ...msg('working'), secret: 'must not echo' });
  const result = await native([input.subarray(0, 2), input.subarray(2, 5), input.subarray(5)], undefined, true);
  assert.equal(result.code, 0);
  assert.equal(result.data.readUInt32LE(), result.data.length - 4);
  assert.deepEqual(JSON.parse(result.data.subarray(4)), { ok: false, error: 'invalid_message' });
  for (const [buffer, error] of [[Buffer.from([1, 0]), 'truncated'],
    [Buffer.from([1, 0, 0, 0, 123]), 'invalid_message'],
    [Buffer.from([255, 255, 255, 255]), 'too_large']]) {
    const r = await native([buffer]);
    assert.equal(JSON.parse(r.data.subarray(4)).error, error);
  }
  assert.equal((await native([frame(msg('working'))], 'https://chatgpt.com/')).code, 1);
});
