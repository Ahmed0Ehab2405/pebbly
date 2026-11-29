const enabled = document.getElementById("enabled");
chrome.storage.local.get({ enabled: false }).then(s => { enabled.checked = s.enabled === true; });
enabled.addEventListener("change", () => chrome.storage.local.set({ enabled: enabled.checked }));
