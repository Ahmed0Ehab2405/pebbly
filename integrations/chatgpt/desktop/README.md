# ChatGPT desktop and Work companion (experimental)

## Rich local Work/Codex hooks

The companion also supports OpenAI's [documented lifecycle hooks](https://learn.chatgpt.com/docs/hooks).
For **local-only Work and Codex**, this is richer and more reliable than screen
polling and can continue while the app window is minimized. Cloud-orchestrated
personal Work tasks do **not** use these local command hooks; ordinary ChatGPT
chat and other unsupported surfaces retain the accessibility fallback below.

From this directory, with the watcher stopped while replacing its executable:

```powershell
./Install-Work-Hooks.ps1
./Start-Desktop-Bridge.ps1
```

In the app, review the definitions under **Settings → Hooks** or **Review hooks**
before trusting them. This is OpenAI's separate hook review, not another Pebbly
Allow prompt. We never bypass that review. Newly trusted definitions may require
a new/resumed local turn. Existing hooks are preserved and backed up; uninstall
only these handlers with `./Install-Work-Hooks.ps1 -Remove`.

The hook process reads a bounded event on stdin, immediately reduces it to fixed
categories, opaque IDs and numeric counters, writes only that sanitized state to
`%LOCALAPPDATA%\Pebbly\chatgpt-hooks`, and exits zero with `{}`. It never returns
approval decisions, model context, tool rewrites or continuation instructions.
The watcher relays the latest state; a slow Pebbly/API prompt cannot block a tool.
Session reducers use a named mutex; matched call IDs prevent an unrelated tool
from clearing an approval request. Late tools cannot revive a stopped turn.

| Claude feature | Local Work/Codex equivalent added | Display / privacy choice |
| --- | --- | --- |
| Prompt started / thinking | UserPromptSubmit, PreModelRequest | Thinking; no prompt retained |
| Current tool / recent steps | PreToolUse | Read/edit/write/search/commands/tests/build/browser/GitHub/documents/media categories; three recent categories |
| Task plan | update_plan / TodoWrite tool input | Done/total counts and progress ring; no task descriptions |
| Files edited | Edit/Write/apply_patch inputs | Opaque unique **target** count; not a claim edits succeeded; no filenames or diff retained |
| Permission request | PermissionRequest | Waiting/attention card; must approve in the app |
| User question | request_user_input / AskUserQuestion | Waiting for an answer |
| Tool result/error | PostToolUse | Observed call count and explicit error/exit-code counters; no output retained |
| Subagents | SubagentStart / SubagentStop | Active subagent count; a subagent ending never ends the main turn |
| Context compaction | PreCompact / PostCompact | Compaction state and count |
| Model failure/retry | PostModelRequest / PreModelRequest | Failed/cancelled model attempt and retry-to-thinking; not falsely labelled task failure |
| Token usage | PostModelRequest.token_usage.total_tokens, when provided | Numeric total only |
| Turn end / interruption | Stop / Interrupt | Distinct ended/interrupted labels; no success guarantee or answer summary |
| Session end | SessionEnd | Clear that session's activity |

Command prefixes are used only to distinguish tests/build/search/read from other
shell work; full commands are neither stored nor displayed. Filenames, project
names, raw IDs, prompts, answers, tool output, tool descriptions, transcripts and
credentials are omitted. File hashes are opaque local identifiers, not a security
boundary against another program already running as the user.

The existing external API renders the pill, elapsed timer, waiting state,
completion interval and plan ring. Its card has 120 characters of secondary text,
so the numeric summary/recent history is bounded. Claude's dedicated card supports
full named task/file lists and answer summaries; that richer content is deliberately
not copied by this privacy-default adapter. Per-app API limits remain three live
items and eight globally. The newest three local sessions are selected.

Hosted tools may not emit local tool hooks, and some specialized paths opt out.
Large events above 256 KiB are skipped, without affecting the task. A malformed
event or hook failure never blocks a tool. Stop means an observed turn stop;
another trusted Stop hook can continue the turn, which later events update.
Plan counts are reported plan state, not proof the work is correct. Token fields
and error shapes vary by tool/model. Background hooks from other sources can
finish out of order; no transcript scraping is used to fill gaps.

Only sanitized snapshots are persisted; stale sessions expire after an hour,
and old terminal states are cleared rather than replayed after 30 seconds.
The accessibility aggregate is suppressed while a recent hook session is active
to avoid duplicate cards. Force-killing the watcher can leave an activity until
Pebbly expires it; cooperative Stop clears its items.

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

The accessibility fallback queries only status-region properties and exact Stop controls. It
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
