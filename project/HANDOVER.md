# Latest handover

## 2026-12-27 · Claude · v0.4.0 packaged, exe files organized

The owner asked to prepare the new release and tidy the exe files. Branch `chore/release-0.4.0`, cut from `fix/I-016-silent-polling` (d403bd8). Not merged, tagged, pushed or published.
- `release\v0.4.0\` is built from fc2577d; checksum in [RELEASES.md](../release/RELEASES.md). `package.ps1` now builds in `target\package` and copies the new exe to the project folder, which had been left at v0.2.0.
- Two superseded preview exes moved from `target\` to `release\archive\` (ignored by Git). The 2026-12-17 one is the former `.pre-silent` rollback copy named in the I-016 records.
- Checks: fmt, clippy `-D warnings`, 77 workspace tests and the 4 opt-in tests (desktop, Claude, Codex, Gemini) pass. The packaged exe starts in demo mode.
- The widget running at the time was the old preview inside `target\`; it was left running. `target\` is otherwise build cache; clearing it awaits the owner's answer.
- Owner request: the package includes `Remove AI Usage Monitor.cmd` (source in `release\`). It deletes named files only, and folders only when empty. Tested with a fake LOCALAPPDATA: cancel, full removal with the widget running, other files kept, and refusal while a copy in another folder runs.
- Found, not fixed: the widget crashes at exit (0xC000000D in ntdll) when closed with WM_CLOSE. v0.3.0 does too. Tray Quit was not tested.
- Before publishing: independent review of I-016, owner approval, and a sanitized change from dev, because local P-008 commits contain personal usage values. That changes the commit, so rebuild with `package.ps1 -Force` and tag that commit.

## 2026-12-21 · Codex · I-016 silent polling

Local preview running on `fix/I-016-silent-polling`, last code commit `ef32adf`. [Resume here](handoffs/2026-12-21-I-016-silent-polling.md) for checks, rollback and pending review. The publication warning below still applies.

## 2026-12-17 · Claude · I-016 Gemini provider implemented

The owner approved I-016, cancelled G0 and chose decisions 1–5 (ring = Gemini Models, 15 min default, tray tooltip only, hidden without Antigravity, recoloured Antigravity mark with "Gm" fallback). Branch `feat/I-016-gemini-provider`, cut from dev and rebased onto `docs/p-008-gemini-feasibility` (e504ce2). No merge.
- Commits: parser (94ab59d), launcher (cc24928), UI, settings and tray (99bf35e), visual fixes (5289f92, cc6f303), docs.
- [Results](reviews/2026-12-17-I-016-results.md): how each review finding was addressed, the checks run, resources and limitations. A23 is added to ACCEPTANCE_CRITERIA. PROVIDER_CAPABILITIES and CHANGELOG (Unreleased) are updated.
- Checks: fmt, clippy -D warnings and workspace tests pass. The ignored `demo_window_controls` and `installed_usage_report` tests pass. The live widget read the real weekly value.
- Resources: the widget idles at 0 ms CPU over 60 s with a 24 MB working set. The CLI peaks at about 181 MB for 2–3 s per check.
- Owner build: `target\x86_64-pc-windows-msvc\release\aum-widget-spike.exe`. Not packaged, signed or released. The owner's running v0.3.0 widget (separate exe) was left alone.
- Next: owner feedback from everyday use. Merging, pushing or releasing needs separate approval. Before publication, prepare a sanitized change from dev, because local P-008 commits include personal usage values.
- Untracked `assets/icons/` and `user_report_images/` untouched.

## 2026-12-17 · Astra → Claude · I-016 local preview

On `docs/p-008-gemini-feasibility`, previous checkpoint `58ee4db`. The owner assigned implementation to Claude and [cancelled G0](../DECISIONS.md). Updated the [plan](handoffs/2026-12-17-P-008-gemini-provider-plan.md), open questions, decisions and session records. Start G1–G5 on a feature branch from dev. Read the [review](reviews/2026-12-17-P-008-astra.md) here before switching. Its G0 recommendation is superseded.

Deliver a local preview after automated checks. The owner will use it normally. No separate observation or manual test script. Report unverified behavior and preserve the safety checks. `git diff --check` passed. No provider calls, code changes or product tests in this handoff. Untracked `assets/icons/` and `user_report_images/` untouched. Merge, push and release need separate approval.

## 2026-12-17 · Astra · P-008 plan review

Reviewed Claude’s draft at `fb8390b` on `docs/p-008-gemini-feasibility` from `b112de9`. Added the [review and verification record](reviews/2026-12-17-P-008-astra.md) and updated the index, status, task ledger and handover. No owner decisions changed. The draft remains intact. Untracked owner folders `assets/icons/` and `user_report_images/` remain untouched.

Both diff checks and 13 targeted offline tests passed. No live CLI, G0 or product changes. Await owner answers Q-G1–Q-G5. Recommend a bounded G0 only, then revisit the peak memory budget, account and age evidence, safe polling, real fullscreen detection and A23 before approving I-016 implementation. Review the personal usage details in earlier local commits and separate deferred I-000b.1 work before public integration. No merge or push.

## 2026-12-17 · Claude · P-008 Gemini feasibility

Owner P0: add Gemini next to Claude and Codex; research first, no code. Branch `docs/p-008-gemini-feasibility`, cut from `docs/i-000b-preview-cache-check` (b112de9), so it carries Astra's I-000b.1 commits and the deferral. Neither branch is merged or pushed.
- [Findings](reviews/2026-12-17-gemini-feasibility.md): consumer Gemini plans left Gemini CLI on 2026-06-18 for Antigravity. `agy usage --output-format json` (1.5.22+) reports five-hour and weekly remaining per model group without an agent turn: the same pattern as Codex. The Gemini app has only a web usage page. Gemini CLI's `retrieveUserQuota` is a private OAuth endpoint, excluded like Claude's (Q9).
- Update: the owner uses the **Antigravity VS Code extension** and uninstalled Gemini Code Assist. Claude ran `agy usage --output-format json` (CLI 1.6.0, managed by the extension) four times: 0 turns, 0 tokens, one weekly bucket, about 2.3 s and 192 MB peak per call, and one new log file per call. Details in the findings.
- The owner pasted an offer from Antigravity's own agent to run the same probe and edit these files; Claude ran it instead. Avoid two agents editing this branch at once.
- Owner decided: same UI and same settings as Claude and Codex, color Steel Blue `#4682B4`. Claude drafted the [provider plan](handoffs/2026-12-17-P-008-gemini-provider-plan.md): data source and safety stop, ring mapping, UI, mark (Antigravity's installed `img/logo.svg`, recolored at runtime, never stored in the repo), settings row, costs and log growth, steps G0–G5, A23, questions Q-G1–Q-G5.
- Next: owner approves the plan and answers Q-G1–Q-G5; then G0 (24-hour observation, still no product code).

## 2026-12-17 · Claude · Claude Desktop deferred

The owner parked I-000b.1 (Claude Desktop and standalone CLI parity) as incomplete, for future development. State when parked:
- A Desktop-only PC showed an old, stale reading, both periods "awaiting a fresh reading". So Desktop use never updated `.claude.json`, and Refresh found no extension `claude.exe`.
- Test guide (kept locally, not published) for Step A (own account, Claude watches the usage entry) and Step B (clean AUMTest account) written; not run. Claude Desktop not installed here yet.
- Known UI gap for later: the details say "Checks /usage: every 5 min" even when no client can refresh.
- To resume: install Desktop, then run Step A from the local guide.

## 2026-12-13 · Astra · I-000b.1 plan review

Branch `docs/i-000b-preview-cache-check`, previous checkpoint 2bf1542. Owner clarified the affected PC uses Claude Desktop. The VS Code step below does not apply there. Added the requirement and decision, capability matrix, architecture, implementation plan, A22, open question and session records. No runtime change. Owner's untracked `assets/icons/` untouched.

Reviewed [Anthropic documentation and Windows setups](../PROVIDER_CAPABILITIES.md#claude-on-windows--2026-12-13). `Get-Command claude -All` found no standalone command and `Get-AppxPackage -Name '*Claude*'` found no package here. No live Desktop or standalone tests, provider calls or product tests. `git diff --check` clean.

Next, check Desktop Settings → Usage on a Desktop-only profile, then test the local Code tab separately. Await owner approval of the [plan](../IMPLEMENTATION_PLAN.md) including whether a CLI companion is acceptable if Desktop alone cannot refresh. Keep Q9 in force and report Desktop-only results separately.

## 2026-12-13 · Astra · I-000b.1 preview support

Local branch `docs/i-000b-preview-cache-check` from dev at 2611bc0. Updated STATUS, TASKS and HANDOVER only. No product or release decision. Untracked owner `assets/icons/` untouched.

- Inspected `git show v0.1.0-preview:crates/aum-widget-spike/src/model.rs` and the matching `claude_refresh.rs`, provider discovery and cache parser at e863eb6. The widget reads the Windows profile's `.claude.json`. Background refresh requires the native x64 executable bundled with a numerically versioned VS Code or Insiders extension in its default location.
- Local PowerShell checks found the bundled executable (2.1.346), profile file and usage entry. No live refresh or automated tests run. No second PC access. File presence alone cannot confirm a valid reading.
- Next, check whether Claude Code in local Windows VS Code displays usage with `/usage`. Right-click the orange ring, choose Refresh Claude and reopen the menu after 15 seconds. Record only the status text. Never transfer account files. No approval pending for diagnosis.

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
