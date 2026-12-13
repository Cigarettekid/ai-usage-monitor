# Latest handover

## 2026-12-13 · Claude · release v0.3.0

The owner reviewed the markers ("looks good") and approved release and publishing.
- feat/I-004e-ring-elapsed-markers merged into dev (75dad0d). chore/release-0.3.0 (86fba87) bumped the version, README.txt and the changelog, and was merged into dev (fb57e7f); main fast-forwarded to it.
- `release\package.ps1` built `release\v0.3.0\`, zip SHA-256 `0504e4ab1fac790fa645880ad143a0069a1a21754bb107e6daf669f863cfb2b6`. The packaged exe reports 0.3.0 and runs (7.9 MB private).
- Annotated tag v0.3.0 is on fb57e7f. main, dev, the task branches and the tag are pushed. The GitHub release has the zip and the .sha256.
- Next: V1.0 checklist (I-004r, 60 Hz and 150/200% DPI, glass on a light system, independent review, signing). New work branches from dev.

## 2026-12-13 · Claude · I-004e ring elapsed markers

Owner brief (approved): elapsed-time markers on both rings, three styles, synchronized sweep. Branch **feat/I-004e-ring-elapsed-markers** from dev (75752c3); not merged, not pushed. Owner's untracked `assets/icons/` untouched.
- **Done:**
  - styles and settings (saved);
  - Settings → Appearance switch and picker with preview;
  - one-clock sweep for arcs and markers;
  - single-provider refresh;
  - a repeated refresh no longer restarts a running sweep;
  - minute-boundary marker movement on the existing `T_MINUTE` wake;
  - reset and hidden-marker rules;
  - style crossfade;
  - bar tick follows the marker;
  - four new `--motion-demo` scenarios and a `--marker` flag.
- **Checks:** fmt, clippy `-D warnings`, 64 unit tests, ignored `demo_window_controls` (extended with marker cases) all pass. Screenshots in three themes. Benchmark: arc frame median 0.10 ms. Idle 0.0 ms CPU over 125 s.
- **Records:** [results](reviews/2026-12-13-I-004e-results.md), [decision](../DECISIONS.md), [motion spec](../docs/MOTION_DESIGN.md) Rings › Elapsed markers, acceptance A12b.
- **Next:**
  1. Owner reviews look and feel.
  2. DPI 150/200%, other sizes, 60 Hz, glass on a light system.
  3. Owner approval to merge to dev.

## 2026-12-12 · Claude · release folders

Owner request: keep every release. `release\package.ps1 [-Label x] [-Force]` reads the workspace version from Cargo.toml, builds with `AUM_RELEASE_LABEL`, and writes `release\v<version>[-label]\` (zip, .sha256, unzipped app); it refuses an existing folder and appends to `release/RELEASES.md`. `build.rs` now generates the resource script (version from Cargo, label in ProductVersion); `icon/app.rc` removed. `/release/v*/` is git-ignored; `dist\` retired (0.1.0 preview moved to `release\v0.1.0-preview\`). For V1.0: set version 1.0.0, run the script, tag after approval.

## 2026-12-12 · Claude · GitHub remote and pin badge

- Remote: private https://github.com/Cigarettekid/ai-usage-monitor (`origin`), all branches and tag `v0.1.0-preview` pushed; branches track origin.
- fix/I-004m-pin-badge (8dd444d): ring pin and clock badges now drawn above the arcs. Merged to dev and main with owner approval; not in the 0.1.0 preview zip.

## 2026-12-12 · Claude · 0.1.0 preview

Owner approved the merge and a release package. feat/I-004m-motion fast-forwarded into dev and main at ca1e816 (main previously held only the bootstrap commit, so no conflicts). Annotated local tag `v0.1.0-preview`. `release\package.ps1` builds and writes `dist\AI-Usage-Monitor-0.1.0-preview-win-x64.zip` (exe + release\README.txt) and a `.sha256`; dist is ignored by Git. Checks on main: fmt, clippy -D warnings, 61 tests + ignored Windows interaction test, packaged exe smoke-run in demo mode. No remote, nothing pushed. New work: branch from dev.
Follow-up (owner-approved): fix/release-static-crt adds `+crt-static` so the exe needs no VCRUNTIME140.dll; merged to dev and main, tag moved to include it.

## 2026-12-12 · Claude · gauge app icon

Owner request. `icon/app.ico` (9 sizes, 16–256, each drawn separately) from `icon/make_icon.py` (Pillow; rerun to change it). `build.rs` finds the newest Windows Kits `rc.exe` (or `RC` env var), compiles `icon/app.rc` (icon + VERSIONINFO) and links the .res into the binary; without rc.exe the build warns and continues without an icon. No new crates.

## 2026-12-12 · Claude · ring right-click menu

Owner request. `ring_proc` WM_RBUTTONUP → `ring_menu(i)`: unpin, hide the popup, `open_menu(Page::Ring(p))`. `menu::Page::Ring`, `Action::RefreshRing`, `menu::width(page)` (quick menu 228 DIP). `refresh_ring` refreshes that provider and calls `launch(i)` for that ring only. Review aid: `--menu --menu-page claude|codex`. Covered in the ignored `demo_window_controls` test.

## 2026-12-12 · Claude · hover halo

Owner brief: the hover ring was clipped. Root cause: the selection stroke (r 21.9 + 0.65 half-width = 22.55 DIP) exceeded the ring bitmap's 22-DIP half-size, and it switched on and off as a hard stroke in the static layer. Fix in `paint.rs` / `main.rs`: `RING_BLEED` 4 DIP on every ring layer, `STACK_PAD` 6, `draw_ring_halo` in a separate cached visual under the static layer with a retargeting opacity fade (`halo_fade`). Checked in dark, light and glass. Idle unchanged (0.0000% CPU, 7.9 MB private).

## 2026-12-12 · Claude · tray icon

Owner request on feat/I-004m-motion. The new `tray.rs` adds a live usage glyph in the notification area (outer ring = Claude 5 h, inner ring = Codex 5 h, both showing used quota) with a two-provider tooltip. The icon is re-added after an Explorer restart.
- Tray left-click shows or hides the widget.
- Tray right-click opens the options menu, which now includes Show/Hide widget.
- Widget right-click does nothing (owner decision). The popup footer now points to the tray icon.
- Also: the Follow Windows animations setting (b373c30).

## 2026-12-12 · Claude · I-004m motion

**Branch:** feat/I-004m-motion, cut from feat/I-004-ui-spike at 148f1ae.
- Commits: 6370746 (P0 docs), 3ff958e (code), plus the results and docs commit.
- Not merged, not pushed. The owner's untracked `assets/icons/` is untouched.
- Records: [Results](reviews/2026-12-12-I-004m-results.md), [motion spec](../docs/MOTION_DESIGN.md), [owner decisions](../DECISIONS.md).

**Done:**
- consumed rings in brand colors with a warning end-cap;
- hover intent reveals details; click pins; Escape;
- motion tokens with retargeting;
- launch reveal; update and reset animations;
- popup glide and crossfade; drag lift and edge snap;
- theme crossfade; provider reflow; simulated fullscreen;
- Settings page: refresh intervals for both providers with a short-Claude-interval warning, motion mode, warning style, snap, Low Resource Mode;
- `--motion-demo` with scenarios, Replay and Stop.

**Checks:** fmt and clippy -D warnings are clean; 60 tests pass, and the ignored `demo_window_controls` Windows test passes.

**Key finding:** Windows Animation effects is off on the owner's PC, so the live widget shows no motion. The demo overrides this for review. Ask the owner how the live widget should behave.

**Next:**
1. Owner feel review, then tune timings.
2. 60 Hz and 150%/200% DPI checks.
3. I-004r resilience.
4. Merges only with owner approval.

## 2026-12-12 · Astra · I-004 Claude refresh

Branch feat/I-004-ui-spike, previous checkpoint 4a78220. Owner requested scheduled and manual /usage in the preview. Added claude_refresh.rs and updated main, menu and model. The [launch guide](../README.md) covers the updated root executable. An older running copy was preserved under target/AI Usage Monitor-fead43e.exe. The owner’s untracked assets/icons/ remain untouched. No merge or push.

Claude Code 2.1.346 returned session and weekly percentages with zero reported model output and cost in the print-mode probe. The Rust command advanced fetchedAtMs on a network-enabled test at 61 s age. A repeat at 8 s did not. Retain the actual age. No continuous five-minute soak or live mouse test yet. Next verify a scheduled cycle in ordinary use and remaining I-004 items below.

Passed cargo fmt --all --check, cargo clippy --workspace --all-targets --offline -- -D warnings, cargo test --locked --offline --workspace (52 tests), cargo test --offline -p aum-widget-spike -- --ignored (2 Windows checks including live /usage), and the locked offline x64 release build. Root executable hash matched the build.

## 2026-12-12 · Astra · I-004 preview update

Branch feat/I-004-ui-spike, code fead43e. [Launch guide](../README.md) and [interaction update](../DECISIONS.md). The project-root AI Usage Monitor.exe is the updated local release build. The older target/release binary was locked by a running instance and was left alone. Owner icons remain untracked and untouched. No merges or pushes.

Updated main.rs, menu.rs and paint.rs for hover-only sweep, click-open details, panel pin control and persistent ring sizes. cargo fmt --all --check and cargo clippy --workspace --all-targets --offline -- -D warnings passed. cargo test --workspace --locked --offline passed 51 tests. cargo test --offline -p aum-widget-spike demo_window_controls -- --ignored passed separately on Windows. Built with the README command plus --offline. No live provider recheck, visual motion timing, mixed-DPI or saved-size restart test. Continue remaining I-004 checks below. Owner approval required for merge.

## Previous Claude handover

2026-12-12 · Claude → Astra (the owner moved coding to Astra because Claude is near its usage limit).

**Branch:** feat/I-004-ui-spike, at 087287c plus this handover commit. It was cut from feat/I-001-qualification (17a698a..717cac5, fe62546, 20a5cbd).
- Not merged, no remote, no push. dev is at 4fc2abe, main at b179113.

**Working tree:** clean except `assets/icons/` (untracked, added by the owner: `providers/claude-color.svg`, `providers/openai-color.svg`).
- Not committed: their use needs the owner's trademark/rights decision.
- The owner may want these instead of the marks the spike loads at runtime from the installed extensions (`crates/aum-widget-spike/src/logo.rs`). Ask before committing or using them.

## State by task
- **I-001 (REVIEW):**
  - Domain model, Claude cache / status-line / Codex app-server readers, directory watcher, `aum-qualify` CLI.
  - 41 tests; see the [results](reviews/2026-12-12-I-001-results.md).
  - Owner guide: docs/guides/I-001-owner-test-guide.pdf.
  - Merge into dev awaits owner approval.
- **I-000b:**
  - Only `/usage` refreshes the Claude cache. Both refreshes on 2026-12-12 (20:15:08 and 21:16:30 UTC) were owner-typed.
  - Ordinary use for 80+ minutes did not refresh it.
  - The watcher ran 21:19 to about 21:50 UTC with no further refresh. It is now stopped; restart it with `target\release\aum-qualify.exe watch-claude`.
  - Codex 5 h `resetsAt` is stable, so the window is fixed.
  - Still pending: the reset crossings (Claude 22:20, Codex 23:17:47 UTC) and the remaining steps.
- **I-004 spike (IN_PROGRESS), `crates/aum-widget-spike`:**
  - Owner UI directions are recorded at the top of [DECISIONS.md](../DECISIONS.md) and in the [interim review](reviews/2026-12-12-I-004-spike-interim.md).
  - Done:
    - rings show remaining in Claude orange (#D97757) and OpenAI green (#10A37F), red below 10%;
    - logos in the center;
    - hover grows the ring ×1.10 and sweeps the arcs;
    - Apple-like zoom-and-fade popup;
    - custom dark menu;
    - WARP renderer by default (idle about 14 MB private, about 0% CPU).
  - Run: `target\release\aum-widget-spike.exe`.
    - Add `--demo` for sample data, `--theme light|dark|glass` for a theme.
    - Review aids: `--open N --pin`, `--menu`, `--bench FILE`.
    - Hardware renderer: `--gpu`.
  - Open owner questions:
    1. Should the popup bars show remaining (they currently show used)?
    2. Logo rights.
    3. Motion speed feel.
    4. Default position (it covers the caption buttons of maximized windows).
    5. Inner-ring legibility.
    6. Glass verdict (no blur seen on a never-activated window).
  - Not done: AccessKit/Narrator, keyboard focus mode, mixed-DPI test, tray, single instance, device-loss recovery.
- **Next after the spike:** the I-004 feasibility record, then Astra's UI_DESIGN revision for the owner directions. The owner then wants to revisit the Claude refresh logic.
  - Recommended: keep the usage endpoint off (Q9).
  - Rejected by Claude: automating `/usage` in a hidden CLI (terms, cost, rate limit).
  - Offered: a "reading is old" reminder, and an Anthropic feature request (Q11).

## Verify on resume
```
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace          # 50 tests: 15 domain, 26 providers, 9 spike
cargo build --release -p aum-qualify -p aum-widget-spike
```

**Tooling:** Rust 1.100.1 MSVC from winget (`~/.cargo/bin`).

**Rules still in force:**
- Never open `~/.claude/.credentials.json` or `~/.codex/auth*`.
- No onWatch (GPL) code.
- No model requests for polling.
- Screenshots: capture only the widget region, never the full screen.
