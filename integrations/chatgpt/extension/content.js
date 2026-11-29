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
      if (detector.active) send("clear");
      path = location.pathname;
      detector.reset();
    }
    if (!enabled) return;
    const stop = document.querySelector('button[data-testid="stop-button"]');
    const busy = !!stop && !stop.disabled && stop.getClientRects().length > 0;
    const now = Date.now();
    const state = detector.sample(busy, now);
    if (state || (busy && now - lastSent >= 30000)) {
      lastSent = now;
      send(state || "working");
    }
  }, 1000);
  addEventListener("pagehide", () => { if (detector.active) send("clear"); });
})();
