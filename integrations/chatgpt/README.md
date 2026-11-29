# ChatGPT Web activity bridge (experimental)

For the **desktop app and Work**, use the separate opt-in
[Windows desktop companion](desktop/README.md). The browser extension below
continues to cover ChatGPT Web; it does not observe desktop-app activity.

An opt-in Chromium extension sends **status only** to Pebbly's documented local
[external activity API](../../DOCS.md). It uses the existing pill/card rendering,
timer, accent, done animation, per-app permission prompt and mute settings.
No Rust provider or browser exception in Pebbly's HTTP security filter is needed.

## What it detects

| Browser signal | Pebbly display | Meaning |
| --- | --- | --- |
| Visible, enabled Stop control (`aria-label="Stop"` / `"Stop generating"`, or legacy `data-testid="stop-button"`) | ChatGPT is responding (`run`) | The web UI appears busy; includes reasoning/generation without distinguishing them. |
| Control absent for two seconds after being observed | ChatGPT response ended (`done`) | Ended, stopped, failed or UI changed. **Not confirmation of successful task completion.** Disappears after Pebbly's five-second done interval. |
| Navigation, tab closure, disabling sharing | `clear` | Best-effort removal of that tab's activity. |

Only `https://chatgpt.com/`, top-level tabs, Brave/Chrome/Edge on Windows. Each browser
tab gets an activity ID based on its numeric tab ID, never a conversation ID.
Pebbly limits an external app to three activities and eight globally.

**Unsupported:** ChatGPT/Codex desktop apps, Work/background task completion,
approval requests, tool details, reasoning content, task progress, reliable error
classification, mobile, Firefox, notifications emitted while a tab is closed.
No desktop notification listener is installed. A notification's disappearance or
free-text wording would not establish these states reliably. This integration
does not claim to be an official ChatGPT hook.

The DOM selector is a heuristic, not a public ChatGPT integration contract. It
may change, be absent in another UI, or disappear temporarily. Browser sleep,
background throttling and suspension delay detection. If no Stop control appears,
there is deliberately no completion alert. Cancel/error can produce “response
ended.” Unknown state never becomes “task succeeded.”

## Privacy and trust boundaries

```text
ChatGPT page controls (isolated content script)
  -> extension worker (opt-in, top frame/origin validation)
  -> Chromium native messaging (one allowed extension ID)
  -> local Node host (strict schema, fixed labels, bounded frames)
  -> 127.0.0.1:<discovered port>/v1/activities/chatgpt-<tab>
  -> Pebbly app permission -> existing pill/card
```

No cookies, session tokens, keys, prompt/response text, titles, account data,
conversation IDs or URLs are transmitted or logged. The content script compares
the path locally to clear on navigation; it never sends it. No private or public
OpenAI API requests, page fetch interception, page-to-extension `postMessage`,
remote scripts, telemetry, or dependencies from npm. Only three status enums,
a protocol version and numeric tab ID cross native messaging. A fixed local
port from `%LOCALAPPDATA%\Pebbly\api.json` is used; its `url` is never followed.
Missing, unreadable or invalid discovery fails delivery without contacting a
fallback port. This avoids sending statuses to another app occupying port 20034.
Responses and input frames are bounded. Redirects and proxies are not used.

The extension has `nativeMessaging`, `storage` and local retry `alarms` permissions and a content
script limited to ChatGPT. Sharing is **off by default**. The existing API is
also off by default and requires separate user consent. Pebbly sees the host as
**ChatGPT Bridge · node.exe**. The Node identity is shared with other scripts
using the same Node executable and app name; this is consent/noise control, not
a security boundary against programs already running as the same Windows user.
A page could imitate the observed control and cause status noise but cannot
choose labels, paths, commands, or destinations. Approval actions never execute.

## Install locally (Windows, PowerShell 7, Node.js 22 or newer)

1. Keep this folder in a stable location. The installer currently requires ASCII
   paths without shell metacharacters for this folder and Node. It writes a local
   launcher/manifest here; moving it requires registration again. No admin rights.
2. Open `brave://extensions`, `edge://extensions` or `chrome://extensions`, turn on Developer mode,
   choose **Load unpacked**, select this folder's `extension` directory. Copy the
   extension ID from that page. Do not enable sharing yet.
3. In PowerShell 7, from this directory, register **only** that extension ID:

   ```powershell
   ./install.ps1 -Browser Brave -ExtensionId YOUR_32_CHARACTER_EXTENSION_ID
   # For other browsers replace Brave with Edge or Chrome.
   ```

   This writes only the selected browser's current-user
   `Software\<vendor>\NativeMessagingHosts\bar.pebbly.chatgpt` registry key.
   No execution-policy changes are made. Review scripts before running them.
   Brave uses `Software\BraveSoftware\Brave-Browser\NativeMessagingHosts`.
   Each browser gets its own generated manifest and launcher.
4. Start Pebbly. Enable **Settings → System → App notifications**. Click this
   extension's toolbar icon and enable **Share local activity status**. Reload
   already-open ChatGPT tabs after first loading/reloading the extension.
5. Click **Test connection** in the extension popup. It checks the native host and
   Pebbly's `/v1` identity without sending an activity or opening a permission prompt.
   It reports missing host registration, disabled discovery, or unreachable Pebbly.
6. Send a prompt in ChatGPT Web. Allow **ChatGPT Bridge** in Pebbly's pill when
   asked (the initial request can wait 20 seconds). Use normal ChatGPT controls;
   no content needs to be shared with the bridge.

Mute/block **ChatGPT Bridge** in Pebbly Settings → System, or disable sharing in
the extension popup. Disable clears tracked activities when delivery is possible.
To uninstall: disable sharing while Pebbly is running, then run
`./install.ps1 -Browser Brave -Remove` (or Edge/Chrome), remove the extension, and delete
this folder if desired. The removal command leaves local generated files so it
cannot delete a second browser's shared launcher accidentally.

## Troubleshooting and lifecycle limits

- `!` badge: native host missing, blocked permission, API disabled, Pebbly not
  running, or another delivery failure. Check browser extension errors and Pebbly
  settings; the badge remains while any tab has an unresolved failure, even if
  another tab succeeds. An untracked tab close cannot clear the warning.
  No conversation text is logged. Use **Test connection** for actionable guidance.
- A 202 permission-pending reply is **not** reported as delivered. There is no
  automatic retry storm. Latest failed states are retained per tab in session
  storage, including ended/clear, and retried on a 30-second browser alarm.
  A new event supersedes that tab's older failed state. A failed completion older
  than 30 seconds or working state older than 90 seconds is cleared rather than
  replayed as a late alert. Browser alarms can be delayed by sleep.
- All operations enter one app-wide FIFO before asynchronous reads, including
  tab close and disable barriers. This prevents prompt replacement from concurrent
  tabs and delayed settings/disable reads overtaking newer status updates.
  Session state survives worker restarts, but is not durable across browser crashes.
- Clear on navigation/close/disable is best effort. Browser crash, extension
  removal, PC shutdown, or undeliverable clear can leave an activity until
  Pebbly's existing **one-hour inactivity expiry**. This bridge does not add an
  independent lease server. Clear it in Pebbly if necessary.
- Use one browser/profile initially: numeric tab IDs can collide across profiles
  or browsers using the same Node executable and app identity.
- There is no new settings toggle in Pebbly: its existing app notifications and
  allow/block/mute controls are the integration settings; the popup is collection
  consent. All status text is fixed English in this experimental bridge.

## Tests and review

From the repository root:

```powershell
node --test integrations/chatgpt/test.cjs integrations/chatgpt/extension.test.cjs
cargo b --locked
cargo t --locked
```

Tests cover the detector with idle/rerender/navigation/disable, extension sender
and state validation, event ordering, tab cleanup, strict native schema, native
process framing/truncation/oversize/invalid origin, safe discovery and loopback
HTTP requests/rejections. Synthetic DOM and mock HTTP tests are **not** a live
ChatGPT or browser native-messaging test. See [Windows validation](VALIDATION.md)
for actual results and the remaining manual matrix.

References: [Chromium native messaging](https://developer.chrome.com/docs/extensions/develop/concepts/native-messaging),
[content script isolation](https://developer.chrome.com/docs/extensions/develop/concepts/content-scripts),
[Edge native messaging](https://learn.microsoft.com/en-us/microsoft-edge/extensions/developer-guide/native-messaging),
[Brave Windows registration used by Bitwarden](https://github.com/bitwarden/clients/blob/main/apps/desktop/src/main/native-messaging.main.ts).
