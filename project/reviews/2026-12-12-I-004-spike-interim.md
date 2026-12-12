# I-004 native UI spike: interim results (2026-12-12, Claude)

The spike is **disposable** (`crates/aum-widget-spike`) and is not production code. It ran in parallel with I-001 to I-003, as the plan allows; the owner asked for it on 2026-12-12. Branch `feat/I-004-ui-spike` is cut from `feat/I-001-qualification` so it can reuse the domain model and the read-only readers. Not merged, not pushed.

## What was built
- **Ring stack window**
  - Win32 popup window styles: tool window, topmost, never activates, no redirection bitmap.
  - Content is DirectComposition + Direct2D/DirectWrite, at per-monitor DPI v2.
  - Default position: top right of the work area, 16 DIP inset.
  - One 44 DIP ring icon per provider, 8 DIP gaps. Outer ring = five hours, inner ring = weekly, both clockwise from 12 o'clock.
  - Ring states:
    - missing data: broken track and "?";
    - stale or reset passed: muted arc and a clock badge;
    - selected: an outline;
    - pinned: a badge.
- **Detail popup** (a second window, also never activates)
  - Header: provider · plan, a status chip (Live / Cached · age / Stale · age), and a pin glyph.
  - Subtitle that states the data age honestly.
  - Per window: percentages with tabular digits, a bar with a two-tone elapsed tick, the elapsed time and countdown, and the local reset time.
  - Footer with the source, the Claude caveat and the pin/menu hint.
- **Motion** (DirectComposition animation curves, so the app does no per-frame work)
  - 160 ms reveal with a 6 DIP slide from the icon side.
  - 110 ms dismiss toward the icon, then a true `SW_HIDE`.
  - Interrupted transitions retarget from the current value.
  - 100 ms content-only reveal when switching provider; the shell stays put.
  - 180 ms ring easing only for a comparable reading in the same cycle; otherwise the ring snaps.
  - Motion is skipped when Windows animations are off or "Reduce motion" is ticked.
- **Interaction**
  - 200 ms hover dwell before details open.
  - 300 ms grace period across the corridor between ring and popup.
  - Click to pin/unpin; hovering another provider is a temporary look, and the pin returns afterwards.
  - Pressing begins pointer capture; moving past the Windows drag threshold drags the whole stack, which follows the pointer directly and is clamped to the work area once on release. A drag never counts as a click.
  - Right-click opens a native menu: Refresh Codex, themes, Reduce motion, live memory figure, Quit.
- **Timers:** none while settled.
  - one wake at the next reset time;
  - minute-boundary label updates only while details are visible;
  - frame timers only during a ring ease.
- **Data**
  - `--demo` uses synthetic data.
  - The default is live:
    - a Claude cache read at startup, then rereads driven by file-change events;
    - a Codex app-server read at startup and on demand from the menu (single flight; the helper exits after each read).
  - No credential files are touched.

## Measurements (Windows 11 Pro 26200 · Ryzen 7 9800X3D · RTX 5070 Ti + Radeon iGPU · 2560×1440)

| Scenario | Renderer | Working set | Private | CPU (machine %) |
|---|---|---|---|---|
| Idle 60 s, details closed | GPU (hardware D3D11) | 52.6 MB | 58.8 MB | 0.018% (0.17 s CPU, driver threads) |
| Idle 60 s, details closed | **WARP (software)** | **18.9 MB** | **7.8 MB** | **0.000%** |
| Idle 90 s, details pinned open | WARP | 23.4 MB | 9.3 MB | 0.000% |
| Live mode idle 30 s, after Codex read | WARP | 23.9 MB | 9.1 MB | 0.000% |

- **Popup show time** (layout + draw + DComp commit, waiting for commit completion; 40 runs each): WARP median 3.3 ms, p95 3.8 ms; GPU median 3.2 ms, p95 3.7 ms. Both are well under one 16.7 ms frame.
- The binary is about 0.7 MB (release build).
- **Decision taken in the spike:** WARP is the default renderer (`--gpu` opts in). The hardware device loads the GPU driver into the process, costing about 50 MB, for surfaces of a few hundred pixels that are redrawn only on change. Composition still happens on the GPU in DWM. This keeps the widget inside the proposed 50 MB idle target with wide margin.
- **Not yet measured:**
  - GPU or DWM composition cost during motion;
  - frame pacing (A12a);
  - fullscreen and training workloads (A15);
  - Codex helper peak (about 0.85 s per read, measured in I-001).

## Findings for design review
1. **Default position collides with title bars.** At the top right with a 16 DIP inset, the rings cover the close/maximize buttons of maximized windows (seen over a browser). Proposal: start below the caption height (about 64 DIP from the top) or at the bottom right above the taskbar. Owner decision; the stack can already be dragged.
2. **Inner ring legibility.** At 44 DIP the weekly ring (radius 13 DIP) is correct (pixel-verified) but visually weak next to the outer ring. Options: a 3.5 DIP stroke, a slightly lighter inner color, or a 48 DIP default.
3. **Glass is unproven.** Windows applies the rounded corners, but over a dark background no blur was visible. That is consistent with the documented risk that a system backdrop on a never-activated window shows its inactive fallback. The DWM backdrop also does not follow the DirectComposition fade or slide. The tinted-solid fallback works. Needs an owner look over a busy background; the likely outcome is a solid default with glass as an experiment.
4. **Claude caveat wording corrected.** The P-006 text "appears after your next Claude Code response" is wrong per I-000b: ordinary responses did not refresh the cache. The spike says "Open /usage in Claude Code to refresh these numbers."
5. Hit testing covers the whole stack rectangle, including the 8 DIP gaps (no input passes through the gaps). Acceptable for the spike; revisit in I-011.

## Not done in this increment (remaining I-004 scope)
- AccessKit / UI Automation and a Narrator pass.
- Keyboard focus mode (tray "Focus providers", arrows, Escape).
- Mixed-DPI and monitor-removal test; WM_DPICHANGED is handled but only lightly exercised.
- Fullscreen suppression, the tray icon and single instance (later tasks per plan).
- Device-loss recovery.
- Owner interaction pass: hover, pin, drag, menu, motion feel.

## Verification run
- `cargo fmt --all`; `cargo clippy --workspace --all-targets -- -D warnings`: clean.
- `cargo test --workspace`: 47 passed (15 domain, 26 providers, 6 spike).
- Screenshots of the ring stack and of the dark, light and glass popups were reviewed during the session; they are not committed. The `--open N [--pin]` option opens details at startup, so no pointer input is needed for review.
- Live run: Codex 26% / 7% with resets at 3:17 PM and Dec 18 11:05 PM PST, matching `aum-qualify`. No Codex helper process was left running afterwards.

## Iteration 2: owner UI directions (2026-12-12)
- **Rings**
  - Rings show remaining in provider colors: Claude orange, OpenAI green; red below 10% remaining; grey when stale or reset-pending.
  - Real provider logos in the center, loaded at runtime from the installed extensions; the monogram is the fallback.
  - Hover grows a ring ×1.10 (compositor scale, 220 ms).
  - Arcs sweep in over 750 ms on hover and on every new reading. Frames are paced by `DwmFlush` on a helper thread that runs only while an arc animates.
- **Popup**
  - Opens with a zoom from 0.90 out of the panel corner nearest the ring, plus a fade: cubic-bezier(0.16, 1, 0.3, 1), 380 ms zoom and 220 ms fade.
  - Closes with a fade to 96%, 170 ms.
  - Compositor curves are now piecewise Hermite fits of any easing curve.
  - The header shows the logo, the provider name, the plan in muted text (trimmed with "…"), the pin glyph and the chip.
- **Custom menu** (its own window; activated only while open, so an outside click or Escape closes it)
  - Dark rounded panel, icon rows, a segmented Light / Dark / Glass control, a Reduce motion toggle switch, a memory readout, and a red-on-hover Quit.
  - Opens with a 160 ms zoom and fade from the cursor corner.
  - Arrow keys and Enter work.
- **Measured:**
  - popup show median 3.2 ms, p95 3.5 ms;
  - all rings per animation frame: median 0.09 ms;
  - live idle 60 s: 14.4 MB private, 27.4 MB working set, 0.0016% CPU (up from 9.1 MB: SVG documents and per-ring visuals).
- **Checks:** clippy clean; workspace tests pass (spike: 9).
- **Verified only by the owner (needs pointer input):** hover growth, arc sweep, popup zoom feel and the menu hover states.
