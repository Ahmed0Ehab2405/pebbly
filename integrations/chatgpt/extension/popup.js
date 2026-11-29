const enabled = document.getElementById("enabled");
chrome.storage.local.get({ enabled: false }).then(s => { enabled.checked = s.enabled === true; });
enabled.addEventListener("change", () => chrome.storage.local.set({ enabled: enabled.checked }));
const button = document.getElementById("test");
const status = document.getElementById("status");
const errors = {
  native_host_unavailable: "Native bridge not found or could not start. Run install.ps1 for this browser with this extension's ID. For Brave use -Browser Brave.",
  discovery_unavailable: "Pebbly discovery file is missing or invalid. Start Pebbly and enable Settings → System → App notifications.",
  unavailable: "Pebbly is not reachable. Restart Pebbly and check App notifications.",
  not_pebbly: "The discovered service is not Pebbly. Restart Pebbly.",
  invalid_reply: "Unexpected bridge reply. Reinstall the updated bridge.",
  storage_unavailable: "Extension storage is unavailable. Reload the extension."
};
button.addEventListener("click", async () => {
  button.disabled = true;
  status.textContent = "Checking local bridge and Pebbly…";
  try {
    const result = await chrome.runtime.sendMessage({ type: "diagnose" });
    status.textContent = result?.ok
      ? "Bridge and Pebbly are reachable. Enable sharing, reload ChatGPT, send a prompt, then allow ChatGPT Bridge in Pebbly if asked."
      : errors[result?.error] || "Connection failed. Reload the extension and test again.";
  } catch { status.textContent = "Extension did not respond. Reload it on your browser's Extensions page."; }
  finally { button.disabled = false; }
});
