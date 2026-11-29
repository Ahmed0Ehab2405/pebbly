const HOST = "bar.pebbly.chatgpt";
const states = new Set(["working", "ended", "clear"]);
// Serialize each tab so slow permission prompts cannot reorder completion/clear.
const queues = new Map();
function forward(tab, state) {
  const previous = queues.get(tab) || Promise.resolve();
  const next = previous.catch(() => {}).then(async () => {
    const settings = await chrome.storage.local.get({ enabled: false });
    if (state !== "clear" && settings.enabled !== true) return { ok: true };
    const key = `tab-${tab}`;
    if (state === "clear") {
      const saved = await chrome.storage.session.get(key);
      if (!saved[key]) return { ok: true };
    } else await chrome.storage.session.set({ [key]: true });
    const result = await chrome.runtime.sendNativeMessage(HOST, { version: 1, tab, state });
    if (state === "clear" && result.ok) await chrome.storage.session.remove(key);
    return result;
  }).then(result => {
    chrome.action.setBadgeText({ text: result.ok ? "" : "!" });
    return result;
  }).catch(() => { chrome.action.setBadgeText({ text: "!" }); });
  queues.set(tab, next);
  next.finally(() => { if (queues.get(tab) === next) queues.delete(tab); });
  return next;
}
chrome.runtime.onMessage.addListener((message, sender, reply) => {
  if (sender.id !== chrome.runtime.id || sender.frameId !== 0 ||
      !Number.isSafeInteger(sender.tab?.id) ||
      !sender.url?.startsWith("https://chatgpt.com/") ||
      !states.has(message?.state)) return false;
  chrome.storage.local.get({ enabled: false }).then(settings => {
    if (settings.enabled !== true && message.state !== "clear") return;
    return forward(sender.tab.id, message.state);
  }).then(() => reply({ ok: true })).catch(() => reply({ ok: false }));
  return true;
});
chrome.tabs.onRemoved.addListener(tab => {
  forward(tab, "clear");
});
chrome.storage.onChanged.addListener((changes, area) => {
  if (area !== "local" || changes.enabled?.newValue !== false) return;
  chrome.storage.session.get(null).then(saved => Promise.all(
    Object.keys(saved).filter(key => /^tab-\d+$/.test(key)).map(async key => {
      await forward(Number(key.slice(4)), "clear");
    })
  ));
});
