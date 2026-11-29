const { test } = require('node:test');
const assert = require('node:assert/strict');
const vm = require('node:vm');
const fs = require('node:fs');
const path = require('node:path');
const Detector = require('./extension/detector.js');
const source = name => fs.readFileSync(path.join(__dirname, 'extension', name), 'utf8');
const tick = () => new Promise(resolve => setImmediate(resolve));
const deferred = () => { let resolve; const promise = new Promise(r => { resolve = r; }); return { promise, resolve }; };

function background(hooks = {}) {
  const listeners = {}, native = [], badges = [];
  const local = { enabled: true }, session = {}, alarms = new Set();
  const chrome = {
    runtime: { id: 'self', getURL: name => 'chrome-extension://self/' + name,
      onMessage: { addListener: fn => { listeners.message = fn; } },
      sendNativeMessage: async (host, message) => {
        native.push({ host, message });
        return hooks.native ? hooks.native(message, native.length) : { ok: true };
      } },
    storage: {
      local: { get: async () => hooks.settings ? hooks.settings(local) : ({ ...local }) },
      session: { get: async key => {
        if (hooks.sessionRead) await hooks.sessionRead(key);
        return key === null ? structuredClone(session) : { [key]: structuredClone(session[key]) };
      }, set: async values => Object.assign(session, structuredClone(values)),
        remove: async key => { delete session[key]; } },
      onChanged: { addListener: fn => { listeners.changed = fn; } }
    },
    action: { setBadgeText: async ({ text }) => { badges.push(text); } },
    tabs: { onRemoved: { addListener: fn => { listeners.removed = fn; } } },
    alarms: { get: async name => alarms.has(name) ? { name } : undefined,
      create: async name => { alarms.add(name); }, clear: async name => alarms.delete(name),
      onAlarm: { addListener: fn => { listeners.alarm = fn; } } }
  };
  vm.runInNewContext(source('background.js'), { chrome, Date });
  const sender = { id: 'self', frameId: 0, tab: { id: 8 }, url: 'https://chatgpt.com/c/private' };
  const send = (state, override = {}) => new Promise(resolve => {
    const handled = listeners.message({ state, privateText: 'never forward' }, { ...sender, ...override }, resolve);
    if (!handled) resolve(false);
  });
  return { listeners, native, local, session, send, badges, alarms };
}

test('worker validates sender/schema and replies with the actual delivery outcome', async () => {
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
  assert.equal((await b.send('ended')).error, 'sharing_disabled');
  b.listeners.changed({ enabled: { newValue: false } }, 'local');
  await tick();
  assert.equal(b.native[1].message.state, 'clear');
  b.listeners.removed(999);
  await tick();
  assert.equal(b.native.length, 2);
});

test('a delayed settings read cannot be overtaken by status or tab close', async () => {
  const gate = deferred();
  let reads = 0;
  const b = background({ settings: async local => {
    if (++reads === 1) await gate.promise;
    return { ...local };
  } });
  const first = b.send('working');
  const ended = b.send('ended');
  b.listeners.removed(8);
  await tick();
  assert.equal(reads, 1, 'later reads must not even start');
  assert.equal(b.native.length, 0);
  gate.resolve();
  await Promise.all([first, ended]);
  await tick();
  assert.deepEqual(b.native.map(x => x.message.state), ['working', 'ended', 'clear']);
});

test('global FIFO holds later tabs and states until an actual pending native response releases', async () => {
  const gate = deferred();
  const b = background({ native: async (_, n) => n === 1 ? gate.promise : { ok: true } });
  const first = b.send('working');
  await tick();
  const second = b.send('ended', { tab: { id: 9 } });
  const third = b.send('clear');
  await tick();
  assert.equal(b.native.length, 1, 'a real unresolved native request blocks all later delivery');
  gate.resolve({ ok: true });
  await Promise.all([first, second, third]);
  assert.deepEqual(b.native.map(x => [x.message.tab, x.message.state]), [[8, 'working'], [9, 'ended'], [8, 'clear']]);
});

test('202 replies retain every tab latest state for retry after consent', async () => {
  let consent = false;
  const b = background({ native: async () => consent ? { ok: true } : { ok: false, status: 202 } });
  await b.send('working');
  await b.send('ended', { tab: { id: 9 } });
  assert.equal(b.session['tab-8'].pending, true);
  assert.equal(b.session['tab-9'].pending, true);
  assert.equal(b.alarms.has('pebbly-retry'), true);
  consent = true;
  b.listeners.alarm({ name: 'pebbly-retry' });
  await tick();
  assert.deepEqual(b.native.slice(2).map(x => [x.message.tab, x.message.state]), [[8, 'working'], [9, 'ended']]);
  assert.equal(b.session['tab-8'].pending, false);
  assert.equal(b.session['tab-9'].pending, false);
  assert.equal(b.badges.at(-1), '');
  assert.equal(b.alarms.size, 0);
});

test('delayed disable enumeration is a barrier before a newly enabled status', async () => {
  const gate = deferred();
  let hold = false, held = false;
  const b = background({ sessionRead: async key => {
    if (hold && !held && key === null) { held = true; await gate.promise; }
  } });
  await b.send('working');
  b.local.enabled = false;
  hold = true;
  b.listeners.changed({ enabled: { newValue: false } }, 'local');
  await tick();
  assert.equal(held, true);
  b.local.enabled = true;
  const newer = b.send('working');
  await tick();
  assert.equal(b.native.length, 1);
  gate.resolve();
  await newer;
  assert.deepEqual(b.native.map(x => x.message.state), ['working', 'clear', 'working']);
});

test('another tab success or an untracked close cannot hide an unresolved failure', async () => {
  let fail = true;
  const b = background({ native: async message => ({ ok: !(message.tab === 8 && fail) }) });
  assert.equal((await b.send('working')).ok, false);
  await b.send('working', { tab: { id: 9 } });
  assert.equal(b.badges.at(-1), '!');
  b.listeners.removed(999);
  await tick();
  assert.equal(b.badges.at(-1), '!');
  fail = false;
  await b.send('clear');
  assert.equal(b.badges.at(-1), '');
});

test('failed clear is retained and retried instead of forgetting the stale activity', async () => {
  let failClear = true;
  const b = background({ native: async message => ({ ok: !(message.state === 'clear' && failClear) }) });
  await b.send('working');
  await b.send('clear');
  assert.equal(b.session['tab-8'].state, 'clear');
  assert.equal(b.session['tab-8'].pending, true);
  failClear = false;
  b.listeners.alarm({ name: 'pebbly-retry' });
  await tick();
  assert.equal(b.session['tab-8'], undefined);
  assert.equal(b.badges.at(-1), '');
});

test('popup diagnostics is isolated from tab senders', async () => {
  const b = background();
  const result = await new Promise(resolve => b.listeners.message({ type: 'diagnose' },
    { id: 'self', url: 'chrome-extension://self/popup.html' }, resolve));
  assert.equal(result.ok, true);
  assert.equal(b.native[0].message.command, 'diagnose');
  assert.equal(b.listeners.message({ type: 'diagnose' },
    { id: 'self', frameId: 0, tab: { id: 8 }, url: 'https://chatgpt.com/' }, () => {}), false);
});

test('content clears after ended on navigation and pagehide, without reading content', async () => {
  let poll, changed, hide;
  let now = 0, busy = false;
  const sent = [];
  const location = { pathname: '/c/secret' };
  const chrome = {
    runtime: { sendMessage: async message => { sent.push(message.state); } },
    storage: { local: { get: async () => ({ enabled: true }) },
      onChanged: { addListener: fn => { changed = fn; } } }
  };
  const document = { querySelectorAll: selector => {
    // The observed live UI has aria-label=Stop and NO data-testid.
    const matchesModernStop = selector.split(',').some(s => s.trim() === 'button[aria-label="Stop"]');
    return busy && matchesModernStop ? [{ disabled: false, getClientRects: () => [1] }] : [];
  } };
  vm.runInNewContext(source('content.js'), { chrome, PebblyDetector: Detector,
    location, document, Date: { now: () => now },
    setInterval: fn => { poll = fn; }, addEventListener: (_, fn) => { hide = fn; } });
  await tick();
  poll();
  assert.deepEqual(sent, []);
  busy = true; poll();
  now = 30000; poll();
  busy = false; poll();
  now = 32000; poll();
  assert.deepEqual(sent, ['working', 'working', 'ended']);
  location.pathname = '/c/another'; poll();
  assert.equal(sent.at(-1), 'clear', 'clear even though detector.active is false after ended');
  const count = sent.length;
  hide();
  assert.equal(sent.length, count + 1, 'pagehide clears even without active generation');
  changed({ enabled: { newValue: false } }, 'local');
  const disabledCount = sent.length;
  busy = true; now = 100000; poll();
  assert.equal(sent.length, disabledCount);
});

test('content ignores hidden/disabled controls and supports both legacy and modern Stop labels', async () => {
  let poll, now = 0, controls = [];
  const sent = [];
  const chrome = { runtime: { sendMessage: async m => sent.push(m.state) },
    storage: { local: { get: async () => ({ enabled: true }) }, onChanged: { addListener: () => {} } } };
  const document = { querySelectorAll: selector => controls.filter(c =>
    selector.split(',').some(s => s.trim() === c.selector)) };
  vm.runInNewContext(source('content.js'), { chrome, PebblyDetector: Detector,
    location: { pathname: '/c/test' }, document, Date: { now: () => now },
    setInterval: fn => { poll = fn; }, addEventListener: () => {} });
  await tick();
  for (const selector of ['button[data-testid="stop-button"]', 'button[aria-label="Stop"]', 'button[aria-label="Stop generating"]']) {
    controls = [{ selector, disabled: false, getClientRects: () => [] },
      { selector, disabled: true, getClientRects: () => [1] }];
    poll();
    assert.notEqual(sent.at(-1), 'working');
    controls.push({ selector, disabled: false, getClientRects: () => [1] });
    poll();
    assert.equal(sent.at(-1), 'working');
    controls = []; poll(); now += 2000; poll();
    assert.equal(sent.at(-1), 'ended');
  }
});
