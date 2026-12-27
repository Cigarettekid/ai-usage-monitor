# Changelog

## 0.4.0 (2026-12-27)
Pre-1.0 release of the standalone widget. Unsigned. Package: `release\v0.4.0\`.
- Windows usage checks suppress console windows and block nested CLI launches, including Antigravity's background updater. Interactive CLI updates are unaffected.
- Gemini through Antigravity (I-016).
  - A third ring in Steel Blue, shown when Antigravity is installed. It reads `agy usage` with no model request.
  - The weekly limit is on the inner arc. The chip shows "Checked · N min", never Live.
  - A failed check keeps the last reading, labeled.
  - Refresh from the ring, the menu or on a schedule: default 15 min, same options as Claude and Codex.
  - The tray tooltip gains a Gemini line.
- `Remove AI Usage Monitor.cmd` in the package closes the widget and deletes the program and its settings after confirmation. It leaves any other files alone.
- Packaging also updates `AI Usage Monitor.exe` in the project folder, so it always matches the newest package.

## 0.3.0 (2026-12-13)
Pre-1.0 release of the standalone widget. Unsigned. Package: `release\v0.3.0\`.
- Elapsed-time markers on both rings (I-004e): Radial tick (default), Small dot or Cutout, with an on/off switch and a preview in Settings → Appearance. They sweep from 12 o'clock together with the arcs at startup and on manual refresh, and move at minute boundaries.

## 0.2.0 (2026-12-12)
Pre-1.0 release of the standalone widget (owner decision: stay on 0.x until the V1.0 checklist passes). Unsigned. Package: `release\v0.2.0\`.
- Fix: the pin and clock badges on a ring are drawn above the arcs, so Claude's arc no longer covers the pin badge.
- Releases are kept side by side under `release\<tag>\`; the exe's version info comes from Cargo.toml.
- Repository published on GitHub; commit history uses a private noreply email.
- Still open for V1.0: Claude refresh resilience (I-004r), 60 Hz and 150 / 200% DPI checks, installer and autostart, code signing, independent release review.

## 0.1.0 preview — native widget preview (2026-12-12)
Owner-approved preview package of the standalone widget; not the V1.0 release. Unsigned. Package: `release\v0.1.0-preview\AI-Usage-Monitor-0.1.0-preview-win-x64.zip` (see [release/RELEASES.md](release/RELEASES.md)).
- Ring stack showing used quota for Claude Code and Codex, details on hover, pin on click, drag with edge snap, Light / Dark / Glass themes, sizes.
- I-004m motion system: launch reveal, adaptive arc updates, confirmed-reset animation, popup glide and crossfades; Full / Reduced / None motion, Follow Windows animations, Low Resource Mode; idle CPU 0%.
- Tray icon with a live usage glyph; options menu (refresh, show/hide, settings, quit).
- Refresh intervals 1 / 5 / 10 / 15 minutes, typed minutes or Manual (default 5), with a red warning for Claude under 5 minutes.
- Right-click a ring for a quick refresh menu placed where its details open; the refreshed ring replays its reveal.
- Soft hover halo; gauge app icon and file details.
- Self-contained exe: the C runtime is linked statically (`.cargo/config.toml`), so no Visual C++ Redistributable is needed.
- Not yet done for V1.0: Claude refresh resilience (I-004r), 60 Hz and 150 / 200% DPI checks, installer and autostart, code signing, independent release review.

## Unreleased — I-004 UI spike, interim (2026-12-12)
- Add the disposable native widget spike: ring stack, detail popup, compositor-driven motion, pin/drag/menu, light, dark and glass themes, live data. WARP renderer by default (about 50 MB less memory than hardware D3D at the same draw speed).

## Unreleased — I-001 qualification setup (2026-12-12)
- Add the Rust workspace: domain model, read-only Claude cache, status-line and Codex app-server readers, a directory watcher, and the `aum-qualify` evidence CLI. 41 tests. No credentials read; OAuth endpoint not implemented.

## Unreleased — planning review (2026-12-12)
- Revise P-007 per owner Q7/Q9/Q10/Q11: client cache primary, endpoint disabled, reusable resilience components, configured versus effective interval, event-driven file monitoring, I-000b cache investigation.
- Propose P-007 per-provider collection and refresh (Claude usage endpoint gated off, 429 design, Codex event-first) and record a source-level onWatch review.
- Draft P-006 plan revisions from owner responses, and record the I-000 evidence report: Codex read feasible; Claude status line does not run in the VS Code panel; official client usage cache found.
- Add Claude's independent P-004a review: recommends approval with amendments and an owner-assisted evidence spike before I-001. Design documents unchanged.
- Refine the visual design for a minimalist appearance and smooth transitions. Add motion, reduced-motion and frame pacing checks.
- Preserve the original package in local Git. Record owner resolutions for Q15, P02 and P09.
- Add dated provider research, proposed design, security and performance gates, task breakdown and acceptance plan. No product release.

## Unreleased — planning package v0.6 (2026-12-12)
- Preserve approved requirements and deferred Q15 from v0.5.
- Add shared cross-agent instructions, session recovery records, Git bootstrap and workflow guidance.
- No application release or implementation yet.
