# I-016 · Windows background refresh review

Local implementation review, base `8c43c9b`, code `ef32adf`. Independent review and owner approval remain open.

## Finding and scope

High impact during games. Six reported focus interruptions occurred 15–16 minutes apart despite one-minute Gemini checks. One event included an agy child of agy. The installed executable contains `--bg-updater`, `MaybeTriggerUpdate`, `ttlStillFresh`, `RunBackgroundUpdate` and `AGY_CLI_DISABLE_AUTO_UPDATE`. This supports a periodic self-update check as the likely cause. The original child's arguments and exact timer were unavailable. No forced update or modification of updater state was used to reproduce it.

All three runtime launchers already requested CREATE_NO_WINDOW. That [creation flag](https://learn.microsoft.com/en-us/windows/win32/procthread/process-creation-flags) affects the launched console program. A nested launch can request its own console. Gemini's old job was optional, attached after spawn and allowed descendants until close. The resource compiler in build.rs runs only at build time.

## Fix and compatibility

Cargo enables JobObjects on the existing windows-sys dependency. The shared aum-providers silent launcher starts each Windows CLI suspended with CREATE_NO_WINDOW and SW_HIDE. It assigns a [one-process job](https://learn.microsoft.com/en-us/windows/win32/api/winnt/ns-winnt-jobobject_basic_limit_information) with kill-on-close before resuming. Failure to contain or resume aborts the check. Codex keeps the job for the app-server transport lifetime. Claude /usage and both Gemini version and usage calls keep it through completion.

Gemini sets AGY_CLI_DISABLE_AUTO_UPDATE=1 and Claude sets DISABLE_AUTOUPDATER=1 only in the launched process. The job limit works independently of whether a CLI honors the variable. The refresh schedule, pipes, timeouts, Gemini signature checks, priority, output cap and user settings remain in place. No system-wide change. Future CLIs requiring helpers or restrictive host jobs could prevent reads. This does not control independently launched IDE processes, brokered services or arbitrary GUI code inside a CLI.

## Verification on Windows

- `cargo fmt --all --check` passed after formatting. `cargo clippy --workspace --all-targets --locked --offline -- -D warnings` passed.
- `cargo test --workspace --offline --locked` passed 77 tests with four opt-in checks skipped. The immediate nested launch test ran a second test executable under the shared launcher and verified that it could not spawn another copy.
- `cargo test --offline --locked -p aum-widget-spike -- --ignored installed_ --test-threads=1` passed all three with normal network access, including two Gemini reads. In the restricted sandbox Claude passed and Gemini and Codex failed. Cargo offline mode applies to dependency resolution. No model prompts were submitted.
- `cargo test --offline --locked -p aum-widget-spike -- --ignored demo_window_controls` passed on the interactive desktop.
- `cargo build --release --locked --offline --target x86_64-pc-windows-msvc -p aum-widget-spike --target-dir target/silent-build` passed in a separate build directory. Verified the installed copy by SHA-256 and matched the ring window to the new process.

## Desktop observation and resource impact

WinEvent hooks counted console and Terminal show and foreground events. Windows denied process-start tracing, so 150 ms process samples checked parentage and later the usage and updater flags. Short-lived processes can escape sampling. Two persistent agy instances belonged to VS Code.

The first observation saw four consecutive one-minute widget launches and no console events. The widget then exited for an unknown reason before the expected updater boundary. No matching Application crash event or new dump was found. The first observation cannot establish continuous operation across the interval.

Relaunched with the updater status already over 17 minutes old. During 86 seconds the widget ran its startup and next scheduled usage checks. The installed_usage_report test also passed again during this observation. No sampled updater launch, console show or foreground change occurred. The updater status timestamp stayed unchanged and the widget was running at the end. Fullscreen games and extended stability remain unverified.

In a separate 72-second sample the widget used 0.094 CPU seconds and peaked at 26 MiB working set. The largest sampled direct CLI child reached 178 MiB. These are separate peaks, not a full performance qualification.

## Rollback

Exit the preview, restore the adjacent .pre-silent backup to the original executable name and relaunch. That restores the earlier popup risk. No settings migration. See the [handoff](../handoffs/2026-12-21-I-016-silent-polling.md) for repository state.
