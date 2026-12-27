# AI Usage Monitor

Windows widget for Codex, Claude Code and Gemini (Antigravity). The current build is a native preview.

## Open the widget

Double-click **AI Usage Monitor.exe** in the project folder. The widget appears at the top right and its icon in the notification area (bottom right; Windows puts it under **Show hidden icons** ^ at first, and you can drag it onto the taskbar). The icon shows used quota: outer orange ring Claude five hours, inner green ring Codex five hours. Hover it for exact numbers. **Left-click** the icon to hide or show the widget; **right-click** it for Refresh, Settings and Quit. If an earlier preview is running, quit it first (older previews: right-click the widget; this one: right-click the tray icon).

- The rings show **used** quota (I-004m). Hover a ring to grow it and, after a short pause, show its details. Click a ring to pin or unpin them; **Pin/Unpin** in the panel does the same; Escape dismisses after clicking inside the panel. Above 90% used a red dot marks the arc end and the panel says **High**.
- Live mode runs Claude Code’s built-in `/usage` at startup and every five minutes by default. Tray icon right-click → **Settings** sets Claude and Codex refresh to 1, 5, 10 or 15 minutes, Custom (type the minutes, or use − and +) or Manual; default 5 minutes. Claude under 5 minutes shows a red rate-limit warning, plus motion, warning style, edge snap and Low Resource Mode. Tray icon right-click → **Refresh Claude** for an immediate check that restarts the timer. Requires the signed-in Claude Code Windows x64 VS Code extension. Claude may reuse a recent reading. The age shown comes from its cache.
- **Right-click a ring** for a small menu, shown where its details appear, that refreshes just that provider. It closes any open or pinned details, and the refreshed ring replays its opening reveal; the other ring stays still. Left- or right-clicking the widget, dragging it, pressing Escape or clicking elsewhere closes the menu without refreshing.
- Drag either ring to move the stack. Tray icon right-click → **Settings** → **Widget size** changes both rings. Live mode remembers the size in `%LOCALAPPDATA%\AI Usage Monitor\ring-size.txt`.
- For sample data, run `& '.\AI Usage Monitor.exe' --demo` in PowerShell. Demo size changes are temporary.
- To review motion, run `& '.\AI Usage Monitor.exe' --motion-demo` and right-click the tray icon → **Motion demo** for scenarios, Replay and Stop. It uses simulated data only. Windows **Animation effects** are off on this PC; the demo overrides that for review. For the live widget, right-click the tray icon → **Settings** → turn off **Follow Windows animations** to animate only this widget; other apps are unaffected.

**Releases** are kept side by side, one folder per version: `release\v0.1.0-preview\`, later `release\v1.0.0\`, `release\v1.1.0\` and so on. Each holds the zip to share, its SHA-256 file and the unzipped app. To make a new one, bump `version` in [Cargo.toml](Cargo.toml) and run `powershell -File release\package.ps1` (add `-Label preview` for a pre-release). The script also replaces **AI Usage Monitor.exe** in the project folder, so that copy is always the newest package. An existing version folder is never overwritten. [release/RELEASES.md](release/RELEASES.md) lists every release with its commit and checksum; the end-user guide is [release/README.txt](release/README.txt).

Local binaries are excluded from Git. Run `cargo build --release --locked --target x86_64-pc-windows-msvc -p aum-widget-spike` in the project directory. Everything in `target\` is build cache, not a release. Superseded preview builds kept for rollback are in `release\archive\`.

Start with [AGENTS.md](AGENTS.md) (Codex) or [CLAUDE.md](CLAUDE.md) (Claude Code), then [document index](docs/INDEX.md) and [current status](project/STATUS.md).

See [provider limitations](PROVIDER_CAPABILITIES.md), [architecture](ARCHITECTURE.md), [widget interaction](UI_DESIGN.md) and [implementation gates](IMPLEMENTATION_PLAN.md).
