const { test } = require('node:test');
const assert = require('node:assert/strict');
const vm = require('node:vm');
const fs = require('node:fs');
const path = require('node:path');
const Detector = require('./extension/detector.js');
const source = name => fs.readFileSync(path.join(__dirname, 'extension', name), 'utf8');
const tick = () => new Promise(resolve => setImmediate(resolve));

function background() {
  const listeners = {};
  const native = [];
  const local = { enabled: true };
  const session = {};
  const chrome = {
    runtime: { id: 'self', onMessage: { addListener: fn => { listeners.message = fn; } },
      sendNativeMessage: async (host, message) => { native.push({ host, message }); return { ok: true }; } },
    storage: {
      local: { get: async () => ({ ...local }) },
      session: { get: async key => key === null ? { ...session } : { [key]: session[key] },
        set: async values => Object.assign(session, values), remove: async key => { delete session[key]; } },
      onChanged: { addListener: fn => { listeners.changed = fn; } }
    },
    action: { setBadgeText: () => {} },
    tabs: { onRemoved: { addListener: fn => { listeners.removed = fn; } } }
  };
  vm.runInNewContext(source('background.js'), { chrome });
  const sender = { id: 'self', frameId: 0, tab: { id: 8 }, url: 'https://chatgpt.com/c/private' };
  const send = (state, override = {}) => new Promise(resolve => {
    const handled = listeners.message({ state, privateText: 'never forward' }, { ...sender, ...override }, resolve);
    if (!handled) resolve(false);
  });
  return { listeners, native, local, send };
}

test('worker rejects foreign senders/frames/sites and forwards only the status schema', async () => {
  const b = background();
  for (const override of [{ id: 'other' }, { frameId: 1 }, { url: 'https://chatgpt.com.evil.test/' }, { tab: {} }])
    assert.equal(await b.send('working', override), false);
  assert.equal(await b.send('approval'), false);
  assert.equal(b.native.length, 0);
  await b.send('working');
  assert.equal(JSON.stringify(b.native), JSON.stringify([
    { host: 'bar.pebbly.chatgpt', message: { version: 1, tab: 8, state: 'working' } }
  ]));
  b.local.enabled = false;
  await b.send('ended');
  assert.equal(b.native.length, 1);
  b.listeners.changed({ enabled: { newValue: false } }, 'local');
  await tick();
  assert.equal(b.native[1].message.state, 'clear');
  b.listeners.removed(999);
  await tick();
  assert.equal(b.native.length, 2, 'unrelated tab closure never sends or prompts');
});

test('worker preserves per-tab event order while a native permission request is pending', async () => {
  const b = background();
  const pending = [b.send('working'), b.send('ended'), b.send('clear')];
  await Promise.all(pending);
  assert.deepEqual(b.native.map(x => x.message.state), ['working', 'ended', 'clear']);
});

test('content script observes controls without reading chat content and clears navigation', async () => {
  let poll, changed, hide;
  let now = 0;
  let busy = false;
  const sent = [];
  const location = { pathname: '/c/secret' };
  const chrome = {
    runtime: { sendMessage: async message => { sent.push(message.state); } },
    storage: { local: { get: async () => ({ enabled: true }) },
      onChanged: { addListener: fn => { changed = fn; } } }
  };
  const document = { querySelector: selector => {
    assert.equal(selector, 'button[data-testid="stop-button"]');
    return busy ? { disabled: false, getClientRects: () => [1] } : null;
  } };
  vm.runInNewContext(source('content.js'), { chrome, PebblyDetector: Detector,
    location, document, Date: { now: () => now },
    setInterval: fn => { poll = fn; }, addEventListener: (event, fn) => { hide = fn; } });
  await tick();
  poll();
  assert.deepEqual(sent, []);
  busy = true; poll();
  now = 30000; poll();
  busy = false; poll();
  now = 32000; poll();
  assert.deepEqual(sent, ['working', 'working', 'ended']);
  busy = true; poll();
  location.pathname = '/c/another'; poll();
  assert.deepEqual(sent.slice(-3), ['working', 'clear', 'working']);
  hide();
  assert.equal(sent.at(-1), 'clear');
  changed({ enabled: { newValue: false } }, 'local');
  const count = sent.length;
  now = 100000; poll();
  assert.equal(sent.length, count);
});
