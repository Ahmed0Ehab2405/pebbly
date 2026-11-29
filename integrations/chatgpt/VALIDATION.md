# Windows validation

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
