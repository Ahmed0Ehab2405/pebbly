# Windows validation

## Official local Work/Codex lifecycle adapter (2026-11-30)

Compared `activities/claude.rs`, `live::claude_msg`, the renderer-facing live
state and the official [OpenAI hook contract](https://learn.chatgpt.com/docs/hooks).
The initial accessibility-only implementation missed this supported richer route.
Added an opt-in reducer/relay for all 14 documented local events, with fixed tool
categories, plan progress, file-target counts, active subagents, compaction,
model failures/cancellation, optional numeric token totals, turn end and interrupt.
See [feature comparison](desktop/README.md#rich-local-workcodex-hooks).

Validation: final native build passed; **700 Rust tests passed**, 20 ignored
(680 library + 5 settings + 15 setup); all **17 browser tests passed**. Six hook
reducer tests cover privacy, specific tool categories, call-correlated permissions,
late/old-turn rejection, subagent/compaction lifecycle and model failure semantics.
Installer tests verify unrelated config, idempotence, JSON arrays, removal and
backups. Real child-process protocol tests verify atomic mailbox replacement,
private-field omission, error counting and neutral `{}` output, including malformed
input. Those synthetic tests use an isolated temporary data directory and do not
pretend to be genuine Work events.

The user's existing companion was cooperatively stopped, updated at the same
already-allowed executable path and restarted. The installer wrote 14 local
hook definitions to the user's hook configuration. OpenAI's review/trust remains
required; it was not bypassed. Live automatic hook delivery after that review
is **pending**, separate from the earlier verified accessibility/API delivery.

Scope: official local hooks work for local-only Work/Codex, not cloud-orchestrated
personal Work or ordinary chat. Hosted/specialized tools can omit local hooks.
No transcript or private API is used to fill those gaps. The current external
API card's text/counter limits and default-redacted metadata remain explicit.

## Native desktop companion (2026-11-30)

Added `pebbly-chatgpt.exe` and opt-in Start/Stop scripts under `desktop/`.
It monitors only authenticated OpenAI Windows package windows using public UI
Automation and publishes fixed aggregate states through Pebbly's external API.

- Built Pebbly, settings and the native companion in the Windows quick profile.
- Full final Windows suite: **694 passed**, 20 ignored (674 library, 5 settings,
  15 setup). Five desktop regression tests cover lifecycle debounce, unknown vs
  success, historical completion, exact source/labels, and concurrent work/attention.
- Initial run hit the Explorer-icon test's documented transient `0x8000000A`
  shell-image error. The rerun and final suite passed; no unrelated test was edited.
- All **17 browser/native-messaging tests** still passed. Start/Stop scripts parse.
- Live native probe of the installed unified ChatGPT app returned
  `readable:true, windows:1, working:2` (Stop and a Working status can both count;
  this is not a task count). No titles, text or descriptions are in the probe.
- Started the watcher as a separate hidden process. The user clicked Allow for
  **ChatGPT Desktop Bridge**. Pebbly saved `allowed:true` for the exact executable;
  its log confirms the Allow decision and subsequent `activity desktop` updates.

Working status is verified against a real Work task. Thinking/Stop were also
observed in the app's accessibility UI. Explicit attention/completed/failed
labels, classic-app live response, minimized/unavailable handling, task ending,
and cooperative stop are adapter/unit-tested or designed behavior unless a live
result is recorded here; they are not claimed as fully live-validated.
No per-chat/cloud event stream is accessed. See [desktop limits](desktop/README.md).

## Bridge 0.2.1 live detector investigation (2026-11-30)

The user's popup reported that the bridge and Pebbly were reachable, but no
activity was shown. A temporary ChatGPT Web chat in the user's Brave was tested
with a synthetic networking prompt. During generation, the visible enabled
button had `aria-label="Stop"` and no `data-testid`. The original detector only
matched `data-testid="stop-button"`, so it could never observe this live UI.
The synthetic response was stopped and the temporary browser tab was closed.

The detector now supports the observed Stop label, Stop generating, and the older
test-id control. It ignores hidden/disabled matches. 17 bridge tests pass, including
modern-control-only generation/end and all three control variants. This live DOM
observation establishes the selector mismatch, not completed end-to-end taskbar
delivery: extension reload and Pebbly's per-app approval still require verification.

## Bridge 0.2.0 follow-up (2026-11-30)

16 bridge tests pass locally, with installer parsing, JavaScript syntax and diff
checks. No Rust source or dependencies changed since the successful 0.1 build
and 689-test Rust run recorded below; those results are not new live UI evidence.

The installed extension's folder was identified using the user-provided extension
ID. Its files were updated in place, and the current-user Brave native host was
registered for only that ID. Discovery and the read-only `/v1` diagnostic returned
`ok:true` against the running Pebbly instance. This does not establish browser
native-host launch or actual DOM/taskbar detection: the user must reload the
extension, approve any browser update prompt, test the connection and try a prompt.

| Review finding | Fix and regression evidence |
| --- | --- |
| 1. Wrong fallback process | Missing/invalid discovery returns unavailable; test intercepts HTTP and asserts no request. No fallback to 20034. |
| 2. Settings/close event overtaking | Enqueue synchronously in one global FIFO; deferred settings test proves no later reads/delivery can overtake, including close. |
| 3. Concurrent permission requests | Global native serialization plus per-tab latest pending state retained in session storage; test holds a real unresolved native promise and separately retries 202 states for two tabs. |
| 4. Disable/re-enable race | Disable enumeration is inside the FIFO barrier; deferred enumeration test verifies working → clear → new working order. |
| 5. Cleanup after ended | Navigation/pagehide send clear regardless of detector.active; test navigates and hides after ended. |
| 6. Premature badge reset | Derive warning from all pending tab records; other-tab success/untracked close cannot hide a failure. Failed clears remain retriable. |
| 7. Immediate native mock | Deferred native response test asserts later states/tabs have not been sent before release. |
| 8. Pipe-coalesced fragmentation test | Child IPC harness acknowledges only after production parser consumed each fragment. Parent waits for that acknowledgment before sending the next fragment. |

Brave installation and popup diagnostics were added because the reported setup
had Pebbly listening but no bridge registration. Brave's current-user registry
location follows the [Bitwarden Windows integration](https://github.com/bitwarden/clients/blob/main/apps/desktop/src/main/native-messaging.main.ts).
Brave Nightly live extension reload/detection remains part of the manual matrix.

## Original 0.1.0 baseline

Recorded 2026-11-30 (Africa/Cairo) on the local Windows development machine.
Base repository commit: `8268e468188ecd08da68eb5655cdef45ca8f660b`.
Node.js `26.13.0`, Cargo `1.100.0`, Windows MSVC target.

| Check | Result |
| --- | --- |
| Bridge tests (`node --test integrations/chatgpt/test.cjs integrations/chatgpt/extension.test.cjs`) | 8 passed. Includes real child-process native framing and mock loopback HTTP; browser/content tests use a synthetic environment. |
| PowerShell installer parser | Passed; installer registration was not run on the user's browser. |
| `cargo b --locked` | Passed: Pebbly and settings executable, quick profile. Public dependency downloads required network access. |
| `cargo t --locked --offline -- --quiet` | Passed with normal Windows access: 669 library + 5 settings + 15 setup tests = 689 passed, 20 intentionally ignored. |
| Initial restricted Rust test run | Process-launch test failed and a socket test stalled. Stopped that test process and reran successfully with normal Windows process/socket access. |
| Existing Clippy warnings | Four in app code (sorting/chunk iteration), one in setup chunk iteration. No Rust source changes in this feature. |
| Node host transport → real Pebbly Windows API | Passed: working, ended and clear returned `ok:true` through the existing `live_api_clients` Rust fixture on its temporary loopback port. Fixture auto-allows callers; this checks parsing and Windows caller identification, not interactive consent or rendering. |
| Live ChatGPT Web + native messaging + taskbar | **Not verified.** Browser extension has not been installed or enabled in the user's profile. |

## Manual acceptance matrix (pending)

Use the installation steps in [README](README.md). Do not share or inspect chat
content when checking protocol payloads; only the three fields should leave the
extension. Browser developer tools can inspect extension messages locally.

- [ ] Chrome: load unpacked, register exact ID, sharing starts off.
- [ ] Edge: same; installer registers the selected browser only, without elevation.
- [ ] Pebbly API off: no delivery; extension indicates attention; no settings auto-enable.
- [ ] API on: first event prompts for `ChatGPT Bridge` / actual `node.exe` path.
- [ ] Deny and mute suppress activity; changing Pebbly permission restores delivery.
- [ ] Ordinary response: active pill, then response-ended for five seconds.
- [ ] Stop response / error: never labelled successful task completion.
- [ ] Long reasoning: responding only while the known busy control is present.
- [ ] Idle/new/history tab: no completion notification merely from opening it.
- [ ] Multiple tabs: distinct activities up to existing Pebbly app limits.
- [ ] Navigate, close tab, disable sharing while responding: clears when reachable.
- [ ] Unrelated tab closure: no native request or permission prompt.
- [ ] Browser/PC sleep, worker restart, browser crash: document stale expiry behaviour.
- [ ] Pebbly restart and non-default discovery port: next update reconnects locally.
- [ ] API 202/403/429/503 and missing host: badge, no retry storm or success claim.
- [ ] Uninstall registration; remove extension; verify remaining activities clear/expire.
- [ ] Desktop Work/background jobs: no claim of detection or completion support.

This is a draft integration until the live browser/taskbar matrix is completed.
