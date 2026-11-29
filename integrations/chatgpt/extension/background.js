const HOST = "bar.pebbly.chatgpt";
const RETRY = "pebbly-retry";
const states = new Set(["working", "ended", "clear"]);
// Every event enters one app-wide FIFO synchronously, BEFORE any storage reads.
// Settings, disable barriers, tab closure, native prompts and retries share it.
let tail = Promise.resolve();
function enqueue(work) {
  const result = tail.then(work);
  tail = result.catch(() => {});
  return result;
}
const tracked = async () => Object.entries(await chrome.storage.session.get(null))
  .filter(([key]) => /^tab-\d+$/.test(key));

async function indicators() {
  const failed = (await tracked()).filter(([, value]) => value.pending);
  await chrome.action.setBadgeText({ text: failed.length ? "!" : "" });
  if (failed.length) {
    if (!(await chrome.alarms.get(RETRY))) await chrome.alarms.create(RETRY, { periodInMinutes: 0.5 });
  }
  else await chrome.alarms.clear(RETRY);
}

async function transmit(tab, record) {
  const key = `tab-${tab}`;
  let result;
  try { result = await chrome.runtime.sendNativeMessage(HOST, { version: 1, tab, state: record.state }); }
  catch { result = { ok: false, error: "native_host_unavailable" }; }
  if (!result || typeof result.ok !== "boolean") result = { ok: false, error: "invalid_reply" };
  if (result.ok && record.state === "clear") await chrome.storage.session.remove(key);
  else await chrome.storage.session.set({ [key]: { ...record, pending: !result.ok, error: result.error || null } });
  await indicators();
  return result;
}

async function update(tab, state) {
  const key = `tab-${tab}`;
  const settings = await chrome.storage.local.get({ enabled: false });
  if (state !== "clear" && settings.enabled !== true) return { ok: false, error: "sharing_disabled" };
  if (state === "clear" && !(await chrome.storage.session.get(key))[key]) return { ok: true, skipped: true };
  const record = { state, at: Date.now(), pending: true, error: null };
  // Save before delivery: worker restart / 202 must not lose another tab's latest state.
  await chrome.storage.session.set({ [key]: record });
  return transmit(tab, record);
}

async function retryPending() {
  const settings = await chrome.storage.local.get({ enabled: false });
  for (const [key, record] of await tracked()) {
    if (!record.pending) continue;
    const tab = Number(key.slice(4));
    // Do not replay an old completion/working signal after a long disconnection.
    const expired = Date.now() - record.at > (record.state === "ended" ? 30000 : 90000);
    if (record.state !== "clear" && (settings.enabled !== true || expired)) await update(tab, "clear");
    else await transmit(tab, record);
  }
  await indicators();
}

chrome.runtime.onMessage.addListener((message, sender, reply) => {
  // Diagnostics checks discovery without sending activity or asking consent.
  if (sender.id === chrome.runtime.id && !sender.tab &&
      sender.url === chrome.runtime.getURL("popup.html") && message?.type === "diagnose") {
    enqueue(async () => {
      try { return await chrome.runtime.sendNativeMessage(HOST, { version: 1, command: "diagnose" }); }
      catch { return { ok: false, error: "native_host_unavailable" }; }
    }).then(reply).catch(() => reply({ ok: false, error: "storage_unavailable" }));
    return true;
  }
  if (sender.id !== chrome.runtime.id || sender.frameId !== 0 ||
      !Number.isSafeInteger(sender.tab?.id) || sender.tab.id < 0 ||
      !sender.url?.startsWith("https://chatgpt.com/") || !states.has(message?.state)) return false;
  enqueue(() => update(sender.tab.id, message.state))
    .then(reply).catch(() => reply({ ok: false, error: "storage_unavailable" }));
  return true;
});
chrome.tabs.onRemoved.addListener(tab => { enqueue(() => update(tab, "clear")).catch(() => {}); });
chrome.storage.onChanged.addListener((changes, area) => {
  if (area !== "local" || changes.enabled?.newValue !== false) return;
  // Enqueue the barrier now; enumeration cannot be overtaken by re-enable.
  enqueue(async () => {
    for (const [key] of await tracked()) await update(Number(key.slice(4)), "clear");
  }).catch(() => {});
});
chrome.alarms.onAlarm.addListener(alarm => {
  if (alarm.name === RETRY) enqueue(retryPending).catch(() => {});
});
