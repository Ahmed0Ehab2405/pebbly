(() => {
  const detector = new PebblyDetector();
  let path = location.pathname; // Compared locally only; never transmitted.
  let enabled = false;
  let lastSent = 0;
  const send = state => chrome.runtime.sendMessage({ state }).catch(() => {});
  chrome.storage.local.get({ enabled: false }).then(s => { enabled = s.enabled === true; });
  chrome.storage.onChanged.addListener((changes, area) => {
    if (area !== "local" || !changes.enabled) return;
    enabled = changes.enabled.newValue === true;
    detector.reset();
    if (!enabled) send("clear");
  });
  // Polling bounds DOM work even while thousands of response mutations arrive.
  // This selector is a best-effort UI heuristic and may need updating with ChatGPT.
  setInterval(() => {
    if (location.pathname !== path) {
      send("clear");
      path = location.pathname;
      detector.reset();
    }
    if (!enabled) return;
    // Current ChatGPT Web exposes aria-label="Stop" without a data-testid.
    // Keep the older selector too; inspect controls only, never message text.
    const busy = Array.from(document.querySelectorAll(
      'button[data-testid="stop-button"], button[aria-label="Stop"], button[aria-label="Stop generating"]'
    )).some(stop => !stop.disabled && stop.getClientRects().length > 0);
    const now = Date.now();
    const state = detector.sample(busy, now);
    if (state || (busy && now - lastSent >= 30000)) {
      lastSent = now;
      send(state || "working");
    }
  }, 1000);
  addEventListener("pagehide", () => { send("clear"); detector.reset(); });
})();
