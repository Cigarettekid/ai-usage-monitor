# AI Usage Monitor

Windows widget for Codex and Claude Code. The current build is a native preview.

## Open the widget

Double-click **AI Usage Monitor.exe** in the project folder. Look at the top right. If an earlier preview is running, right-click it and choose **Quit AI Usage Monitor** first.

- Hover to replay the two remaining-quota arcs. Click a ring to see details. Choose **Pin** inside the panel to keep it open or **Unpin** to restore automatic dismissal.
- Live mode runs Claude Code’s built-in `/usage` at startup and every five minutes. Right-click → **Refresh Claude** for an immediate check that restarts the timer. Requires the signed-in Claude Code Windows x64 VS Code extension. Claude may reuse a recent reading. The age shown comes from its cache.
- Drag either ring to move the stack. Right-click → **Widget size** changes both rings. Live mode remembers the size in `%LOCALAPPDATA%\AI Usage Monitor\ring-size.txt`.
- For sample data, run `& '.\AI Usage Monitor.exe' --demo` in PowerShell. Demo size changes are temporary.

Local binaries are excluded from Git. Run `cargo build --release --locked --target x86_64-pc-windows-msvc -p aum-widget-spike` in the project directory. Copy `target\x86_64-pc-windows-msvc\release\aum-widget-spike.exe` to the project root as `AI Usage Monitor.exe` after quitting the preview.

Start with [AGENTS.md](AGENTS.md) (Codex) or [CLAUDE.md](CLAUDE.md) (Claude Code), then [document index](docs/INDEX.md) and [current status](project/STATUS.md).

See [provider limitations](PROVIDER_CAPABILITIES.md), [architecture](ARCHITECTURE.md), [widget interaction](UI_DESIGN.md) and [implementation gates](IMPLEMENTATION_PLAN.md).
