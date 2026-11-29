# ChatGPT desktop and Work companion (experimental)

This optional native Windows watcher brings the **ChatGPT desktop app, ChatGPT
Work and the unified Codex desktop app** into Pebbly using public Windows UI
Automation. No browser extension, Node.js or OpenAI API key is needed for this
companion. It sends fixed labels to Pebbly's documented local activity API.

## Start and stop

1. Extract the desktop test package to a stable directory. Keep
   `pebbly-chatgpt.exe` beside these scripts.
2. Run Pebbly and enable **Settings → System → App notifications**.
3. Open ChatGPT desktop and leave its window available (it can be behind another
   window). In PowerShell 7, from this folder, run:

   ```powershell
   ./Start-Desktop-Bridge.ps1 -Probe  # prints only fixed booleans/counters
   ./Start-Desktop-Bridge.ps1
   ```

4. Allow **ChatGPT Desktop Bridge** in Pebbly's taskbar pill. This executable is
   a different sender from the browser's `node.exe`, so consent is separate.
5. Work in ChatGPT normally. Its observed status appears in Pebbly alongside
   Spotify/weather. Scroll over the pill to change the selected activity.

Stop with `./Stop-Desktop-Bridge.ps1`. It requests a cooperative clear and exit;
an in-flight permission request can delay it by about 30 seconds. Force-killing
the watcher or losing Pebbly can leave a stale activity until Pebbly expires it.
No startup entry, scheduled task, settings change, app injection or approval
automation is installed. Run Start again after a restart if desired.

## Signals and practical limits

| Accessible signal in an authenticated app window | Pill |
| --- | --- |
| Work/sidebar status Working or enabled Stop button | ChatGPT desktop is working |
| Thinking/Reasoning status region | ChatGPT desktop is thinking |
| Explicit approval/input/attention status region | ChatGPT needs your attention |
| Newly observed Completed/Task completed after activity | ChatGPT reports completion |
| Newly observed Failed/Task failed after activity | ChatGPT reports an error |
| Observed activity stops for at least three seconds | ChatGPT desktop activity ended (not proof of success) |
| App closes, minimizes, or accessibility becomes unreadable | Clear; never pretend completion |

Working/Thinking/Stop were observed in the installed unified app. Other exact
status labels are conservative adapters and need live acceptance testing on each
app version; if a label is absent or different, that state is not detected.

This is one **aggregate desktop activity**, not a per-chat task list. Background
Work tasks can be detected when their status is exposed in the app's rendered
sidebar/status UI, even while another chat is open. Tasks omitted by the app,
collapsed/virtualized lists, closed/minimized windows, other computers, or
cloud jobs with no exposed status cannot be monitored reliably. The bridge
does not claim universal background completion or full Work telemetry.

English accessibility labels are supported initially. UI changes can break
detection. A disappearing Stop control can mean cancellation or failure. Approvals
are shown only as attention indicators and must be reviewed in ChatGPT itself;
the watcher never clicks, accepts or executes an action.

## Privacy and source authentication

Windows identifies the owner process by its package family, restricted exactly
to `OpenAI.Codex_2p2nqsd0c76g0` and
`OpenAI.ChatGPT-Desktop_2p2nqsd0c76g0`. A window merely titled ChatGPT or an
unpackaged executable with that name does not match.

The watcher queries only status-region properties and exact Stop controls. It
does not use text/value patterns or read document bodies, chat titles, prompts,
responses, task descriptions, local conversation databases, session files,
cookies, credentials, network traffic or undocumented endpoints. UI labels are
never sent or logged: only fixed prewritten status labels leave the process.
Accessibility content is not an authenticity guarantee for task success.

Discovery must be valid; there is no fallback port. Destination is literal
`127.0.0.1` and Pebbly's `/v1` identity is checked before sending. No proxies,
redirects, remote connections or automatic approvals. A malicious local program
running as the same user remains outside this consent boundary, as with the
existing external API.

## Build

From the repository root:

```powershell
cargo build --locked --profile quick --config "build.rustc-workspace-wrapper='clippy-driver'" --bin pebbly-chatgpt
cargo t --locked
```

Copy `target/quick/pebbly-chatgpt.exe` beside these scripts. The watcher is a
separate process so Windows accessibility cannot block Pebbly's UI thread.
Provider transaction/connection timeouts are set, but hung third-party UI
Automation providers may still need the watcher restarted.

Sources: [Windows UI Automation properties](https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-propertiesforclients),
[GetPackageFamilyName](https://learn.microsoft.com/en-us/windows/win32/api/appmodel/nf-appmodel-getpackagefamilyname).
