# Owner decisions

## 2026-12-27 · release v0.4.0

The owner approved publishing v0.4.0 with the Gemini ring, silent polling and a remover for the program and its settings. It went out before the independent review of I-016 and with a known crash at exit, both recorded in the [handover](project/HANDOVER.md).

## 2026-12-21 · Silent background refresh (I-016)

The owner requires Windows background checks to preserve foreground focus and avoid visible consoles, including nested launches. Keep usage functionality and Windows Terminal settings unchanged. The [local fix](project/reviews/2026-12-21-I-016-silent-polling.md) documents the implementation and its compatibility limits.

## 2026-12-17 · Gemini through Antigravity (P-008)

Gemini is the next provider (owner P0). It is read from **Antigravity** (the owner uses the Antigravity VS Code extension; Gemini Code Assist was uninstalled) with its official `agy usage` command. It gets the **same UI and the same settings** as Claude and Codex, in **Steel Blue** (`#4682B4`). Claude Desktop parity (I-000b.1) is parked as incomplete.

**Owner update for the local preview.** Skip G0 entirely and proceed directly to implementation in the [provider plan](project/handoffs/2026-12-17-P-008-gemini-provider-plan.md). Do not run a separate 24-hour observation before or alongside development. The owner will evaluate the built preview during normal use, without a scripted manual test. Keep automated checks and report unverified behavior. This supersedes the G0 recommendation in the [independent review](project/reviews/2026-12-17-P-008-astra.md). Merge and publication still require separate approval.

## 2026-12-13 · Claude Desktop and standalone CLI parity

The owner wants Claude Desktop and the standalone Claude Code CLI to have the same widget functions as the VS Code extension. A Desktop user should be able to monitor their subscription without installing VS Code. This is a product requirement. [Integration options and verification](PROVIDER_CAPABILITIES.md#claude-on-windows--2026-12-13) are under review. Q9 remains in force.

## 2026-12-13 · release v0.3.0

The owner reviewed the elapsed markers ("looks good") and approved merging I-004e and publishing a new release. It is **v0.3.0**: a new feature on 0.x, published on GitHub Releases like v0.2.0.

## 2026-12-13 · elapsed-time markers on the rings (I-004e)

The owner approved elapsed-time markers on both rings of every provider, with these choices:
- **Three styles,** selectable under Settings → Appearance with a live preview: Radial tick (default), Small dot, Cutout. A **Show elapsed-time markers** switch turns them off. Both settings are saved and apply to every ring.
- **Startup and manual refresh:** both arcs sweep from zero and both markers move clockwise from 12 o'clock on one shared clock (start, duration, easing), so all four arrive together. The startup provider stagger is kept. A manual refresh animates only that provider's ring.
- **Background updates** never replay the sweep. Arcs and markers move from their current positions, and unchanged elements stay still. Markers do not rotate continuously: they move at minute boundaries, using the existing minute wake.
- **Resets:** a marker moves to a new cycle only on a confirmed reset, together with the arc. An expected reset with no fresh reading hides the marker. With no trusted cycle (rolling or unknown), there is no marker.
- **Interaction:** hover, details, theme changes and fullscreen exit never restart or reset markers. A style change crossfades.

Implementation choices (Claude, for owner review):
- A repeated manual refresh during a running sweep lets that sweep finish; new data retargets it.
- On the minute tick, moves under about 1.8° (half a DIP) are placed in one redraw; larger moves glide.
- The bar tick in the details follows the ring marker during sweeps.
- Markers are drawn in the existing arc layer, not rotated by the compositor, so they stay frame-exact with the app-drawn arcs; see [results](project/reviews/2026-12-13-I-004e-results.md).

## 2026-12-12 · public repo and v0.2.0

- Before publishing, every commit and tag was rewritten to the owner's GitHub noreply email (one approved force push on the then-private repo; files unchanged; backup bundle kept by the owner). This repository's Git config uses that email from now on. Then the repository was made **public**.
- The next release is **v0.2.0**, not v1.0.0: the owner keeps 0.x until the V1.0 checklist (I-004r, 60 Hz and DPI checks, independent review, signing) passes.

## 2026-12-12 · one folder per release

Every release is kept under `release\<tag>\` (v0.1.0-preview, v1.0.0, v1.1.0, …) with its zip, SHA-256 and unzipped app; earlier releases are never overwritten. The version comes from Cargo.toml (also embedded in the exe's file details); `-Label` marks pre-releases. Binaries stay out of Git; `release/RELEASES.md` records tag, date, commit and checksum.

## 2026-12-12 · GitHub remote

The owner approved a GitHub repository: **private** `Cigarettekid/ai-usage-monitor` (remote `origin`, default branch main). All branches and the `v0.1.0-preview` tag were pushed after a history scan found no secrets. Pushes stay on task branches per GIT_WORKFLOW; no force pushes. The untracked `assets/icons/` is not pushed.

## 2026-12-12 · merge to main and preview package

The owner approved merging feat/I-004m-motion into main locally (no push) and producing a release-style package. It is labelled **0.1.0 preview**, not V1.0: the owner accepts that the independent review, signing, installer, I-004r and remaining DPI and refresh-rate checks are still open. Local tag `v0.1.0-preview`.

## 2026-12-12 · app icon: gauge

The executable's icon is an original gauge glyph (dark dial, arc from OpenAI green to Claude orange, needle) to signal usage. It is generated by `crates/aum-widget-spike/icon/make_icon.py` and embedded by `build.rs` with the Windows SDK resource compiler. The file details read "AI Usage Monitor". The tray icon stays the live usage glyph. The untracked `assets/icons/` files are not used.

## 2026-12-12 · right-click a ring to refresh it

Supersedes "right-clicking the widget does nothing". Right-clicking a ring closes any open or pinned details and opens a small menu at the pointer with **Refresh <provider>** (disabled while that provider is refreshing) and a status line. Refresh runs that provider's normal refresh and replays only that ring's launch motion; the other ring does not animate. The menu opens with motion unless the effective motion mode is Reduced (fade only) or None (immediate). The tray menu keeps Refresh, Settings and Quit.

Owner follow-up: the ring menu opens where that ring's details open (beside the ring, top-aligned, same side, same ring-side edge), not at the pointer. Any press on the widget closes an open menu. A left click or right click that closes it does only that (no pin, no new menu); a press that turns into a drag closes it and still moves the stack. Escape and clicking outside also close it.

## 2026-12-12 · hover halo instead of a selection ring

Owner brief: the hover emphasis ring showed a clipped edge. The hard brand-colored selection stroke is removed. Hover now shows a soft brand-colored halo that fades in and out (FAST, compositor opacity) together with the 1.05 scale. Ring layers get a 4-DIP transparent bleed and the stack padding grows from 4 to 6 DIP so neither the halo nor the scale is clipped at any ring size. No blur effect is used.

## 2026-12-12 · refresh interval choices

Both Claude and Codex offer 1, 5, 10 or 15 minutes, Custom (typed minutes, 1–1440, with −/+) or Manual. Default 5 minutes for both. When Claude's interval is under 5 minutes (1 min or a typed value), a red warning appears under its buttons: frequent /usage shares Claude's rate limit and checks may fail. This replaces the earlier 5/10/15/Manual set and the under-15-minute note.

## 2026-12-12 · tray icon holds the options

The widget gets a notification-area (tray) icon, in hidden icons by default. The icon is a live usage glyph: outer ring = Claude five hours, inner ring = Codex five hours, used, in brand colors; the tooltip lists both providers. Left-click shows or hides the widget; right-click opens the options menu (refresh, show/hide, settings, quit). Right-clicking the widget itself does nothing for now until the owner finds a worthwhile use. This approves the tray, previously only proposed.

## 2026-12-12 · widget-only motion

Windows Animation effects stay off on the owner's PC; only this widget should animate. Settings → **Follow Windows animations** (on by default, for accessibility) can be switched off so the widget uses its own Motion setting. The widget only reads the Windows setting and never changes it, so other apps are unaffected. Low Resource Mode still turns motion off.

## 2026-12-12 · I-004m motion plan approved with revisions

The owner approved the [I-004m plan](project/handoffs/2026-12-12-I-004m-motion-plan.md) with these decisions. They supersede the remaining-ring, hover-sweep, click-to-open and red-arc directions below. Specification: [Motion design](docs/MOTION_DESIGN.md).

- **C1** Rings show consumed quota for both rings.
- **C2** The hover sweep is removed entirely. Hover never restarts ring animations.
- **C3** Hover reveals provider details. Left-click pins or unpins the popup. The footer pin control stays. Escape dismisses or unpins.
- **C4** Brand colors stay (Claude #D97757, OpenAI #10A37F). Above the warning threshold (default 90% used) show a subtle red end-cap and warning text. Warning style is configurable (end-cap, full arc, off).
- **C5–C8** as planned: launch sweep only at launch or provider addition; Full / Reduced / None motion modes; popup 0.96→1 over 240 ms with 6 DIP translation; ring hover 1.05.
- **Edge snapping** on by default with an option to disable it. **Default motion mode** Full, lowered by the Windows animation setting and Low Resource Mode.
- **Refresh interval** 5, 10, 15 minutes or Manual, for both Codex and Claude (owner extended it to Codex). Show a warning that short Claude intervals run /usage often and can be rate limited. Do not measure the Claude refresh cost for now. Avoid scheduled refreshes during fullscreen and Low Resource Mode. No visual interaction may trigger a provider refresh.
- **Claude refresh resilience** (back-off, cooldown, circuit breaker) is a separate task before V1.0 and does not block the motion prototype.
- **Visual quality:** cached logos and static ring surfaces stay sharp under hover scaling and DPI changes; no SVG reload or bitmap regeneration during interaction; hit-testing and corridors stay consistent during glides; no accidental dismissal or input lag.
- **High refresh rate:** time-based interpolation; the 40-frame budget is a reference, not a limit; evaluate on 60 Hz and high-refresh monitors; all animation work terminates.
- **Motion demo mode** with simulated data only, individual scenarios, replay and an explicit stop, so the owner can review the feel before final polish.
- No merge or push without separate owner approval.

## 2026-12-12 · Claude refresh in the local preview

Owner requested background Claude Code `/usage` every five minutes and on Refresh Claude. Use the installed client's built-in command. This supersedes passive-only scheduling for the preview. The cache remains the data source. Q9 remains unchanged. No direct endpoint access or credential handling.

## 2026-12-12 · I-004 interaction update, superseding Q15

Hover animates the selected provider’s remaining-quota rings only. Left-click opens details. Pin and Unpin belong inside the panel. Preserve the right-click menu and add widget sizing. Astra takes over coding from Claude on the existing spike.

## 2026-12-12 · owner UI directions during the I-004 spike
The owner gave these directions while reviewing the spike. Claude applied them in the spike only; the production design (UI_DESIGN.md) still needs an Astra revision.
- **Order of work:** UI first; the Claude refresh logic is revisited afterwards. Only `/usage` refreshes the Claude cache (both refreshes on 2026-12-12 were owner-typed).
- **Rings show remaining, not consumed.** The colored arc is what is left. This supersedes the Round 2 wording "outer 5h and inner weekly consumption".
- **Provider colors:** Codex OpenAI green (#10A37F), Claude orange (#D97757).
- **Center mark:** the provider's logo replaces the text monogram.
  - The spike loads the marks at runtime from the provider's own installed VS Code extension and never stores them in the repository.
  - Distribution use still needs a rights/trademark decision.
- **Low remaining turns red:** by default when less than 10% is left (configurable later, Q17).
- **Popup motion:** smooth, Apple-like opening instead of a jump. The spike uses a zoom from 0.90 and a fade, with a fast-start, gentle-settle curve, no overshoot, 380 ms.
- **Ring hover:** the ring grows slightly (×1.10) and its arcs sweep in when hovered or refreshed.
  - This deliberately departs from UI_DESIGN "never animate through invented values".
  - Accessibility values and text still update immediately.
  - Reduce motion and the Windows animation setting disable it.
- **Right-click menu:** a modern custom dark menu with settings, replacing the Windows default menu.
- **Open for the owner:** should the popup bars also show remaining? They still show used, as in the reference screenshot.

## 2026-12-12 · P-005 final plan approval

The owner states that the owner and Astra both approve the entire plan, and authorizes coding. The approved revision is **5fc75fd** on docs/p-007-provider-refresh: P-004 as amended by P-006 and P-007 revision 2, plus the [Astra review](project/reviews/2026-12-12-P-007-astra.md) notes. Those notes are:
- manual reads share the interval budget (at most 60 starts per hour at 1 min);
- the breaker opens after 3 consecutive transient failures, then allows a single delayed probe;
- the 120 s recency window is measured from observation time;
- check the account before comparing cache fetch times;
- Codex uses per-read launches from the discovered extension;
- I-000b runs alongside qualification and includes a terminal session.

The approved planning branch integrates into dev by fast-forward. Implementation proceeds task by task from dev per the [roadmap](IMPLEMENTATION_PLAN.md). Merging each task into dev still requires review and owner approval. No remote or push is authorized.

## 2026-12-12 · owner decisions Q7, Q9, Q10, Q11

- **Q7 approved.** The unofficial VS Code extension usage cache (`cachedUsageUtilization`) is the **primary Claude source for V1.0**, with the status line as an additional source where available.
- **Q9.** The OAuth usage endpoint stays **disabled** until an acceptable authorization mechanism exists. Preserve the architectural ability to support it later. No endpoint client or authentication code in V1.0, including test builds.
- **Q10 approved with revisions:**
  1. Resolve the conflict between the 1- and 3-minute options and the 12-per-hour cap, and distinguish configured from effective intervals.
  2. Don't overengineer the disabled endpoint. Build reusable scheduling, rate-limit, backoff, breaker and cache-fallback interfaces, and defer endpoint-specific authentication.
  3. Investigate the VS Code cache's real behavior: update frequency, other windows, terminal, browser and other devices, VS Code closed, the usage view as a refresh trigger, and resets.
  4. Use event-driven file monitoring instead of polling.
  5. Keep Claude and Codex fully independent.
  6. Preserve strict low-resource requirements.
- **Q11.** Contacting Anthropic or filing a feature request is optional and must not block V1.0.
- Claude revises P-007 accordingly and Astra reviews it. **No merge or production implementation until final owner approval.**

## 2026-12-12 · owner request P-007 (proposal, not approval)

The owner prefers independent, account-wide Claude monitoring through `api/oauth/usage`, **only if an acceptable authorization mechanism is established first**. The local VS Code cache stays as a fallback.

The owner asks for:
- user-configurable Claude intervals (1, 3, 5 default, 10, 15, 30 min, or manual), with honest 429 warnings;
- a full 429 prevention and recovery design, with no credential rotation, cookie extraction or other limit bypass;
- an independent, event-driven-first Codex strategy;
- per-provider schedulers, state, settings and recovery;
- a source-level review of onWatch.

No new authentication mechanism or architecture change takes effect until the owner approves the [P-007 proposal](ARCHITECTURE.md).

## 2026-12-12 · responses to Claude's P-004a review

The owner agrees with the [P-004a review](project/reviews/2026-12-12-P-004a-claude-review.md) and approves its proposed direction, subject to targeted revisions of the plan. This is not final P-005 approval. **Production implementation stays blocked until the revised plan and the I-000 evidence results are reviewed and approved.**

- **Q1 · Environment.** The owner uses Claude Code mainly through the **VS Code panel**. Whether the status-line feed reaches that environment is the first I-000 check.
- **Q2 · Claude trust.** **Trusted Single Account Mode is the default.** Strict Mode is an optional setting that keeps Claude display-only. Communicate verification limits clearly. Never mix history across accounts: an account change, or an ambiguity about one, starts a new binding and history segment. This refines the 2026-12-12 P02 decision for the default mode.
- **Q3 · Claude cycles.** Approved, conditional on evidence. If I-000 shows Claude's usage windows are fixed, show the elapsed-time marker and send *expected* reset notifications. Visibly distinguish expected resets from confirmed resets.
- **Q4 · Plan label.** Prefer documented plan information. Undocumented fields may be used only if read safely without credential access, and must be labeled unofficial. Provide manual plan selection and an Unknown Plan fallback.
- **Q5 · Sequencing.** Accept the three milestones (M1 daily driver, M2 polish, M3 hardening) and the revised benchmark approach. **Low resource consumption is a fundamental requirement at every milestone**, not only during hardening.
- **Q6 · I-000 authorized.** Use the owner's installed clients and ordinary activity. Do not read credentials, generate unnecessary AI requests, consume additional quota or collect sensitive conversation content.
- Coordinate the plan revision with Astra through the shared repository. Claude drafts the targeted revisions, Astra reviews them, and the owner approves.

## 2026-12-12 · Claude review before implementation

The owner requests Claude Opus's independent validation and engineering opinion before implementation. Complete P-004a and present the findings for discussion before P-005. This request grants no plan approval, merge authorization or permission to start I-001.

## 2026-12-12 · visual and motion refinement

The owner wants a polished, Apple-inspired minimalist visual style across V1.0 and fluid transitions throughout, especially when opening windows and popups. This supersedes the earlier design proposal to disable all animation. Retain the resource, accessibility and fullscreen constraints. Exact styling, timings and performance thresholds in [UI design](UI_DESIGN.md) remain proposals. Plan approval is still pending.

## 2026-12-12 · owner responses after Round 3

These decisions supersede earlier deferrals, including the original planning prompt.

- **Q15 resolved.** Hover shows details. Left-click pins or unpins them. Drag cancels activation. Enter mirrors left-click, Escape dismisses. Right-click or Shift+F10 opens a secondary menu with refresh and settings. Fullscreen hides details and Low Resource Mode preserves refresh limits.
- **P02 resolved conditionally.** Accept passive Claude readings for V1.0, subject to verification. Monitoring continues when idle, age stays visible, and alerts and durable history are withheld when identity or freshness cannot be verified. No independent Claude background fetch is assumed.
- **P09 resolved.** Keep main stable. Review short-lived task branches into dev and review releases from dev into main. Owner approval is required for merges. No remote or push authorized.
- These choices do not approve a technology stack, proposed defaults, benchmarks, implementation plan, merge or release.

## Earlier rounds

Round 2 supersedes Round 1 release scope where inconsistent.
- Long-term hybrid application; V1.0 widget only, web dashboard later.
- Windows, subscription-based Codex and Claude Code, account-wide target, adaptive refresh, auto-start.
- All eight original metric categories retained on roadmap; availability not guaranteed.
- Automatic plan detection, dynamic quota windows, Claude-style elapsed marker and reset labels.
- One dual-ring group per connected provider, outer 5h and inner weekly consumption where applicable, centered provider icon, vertically stacked at top-right, draggable, lower-left provider popup. Configurable appearance.
- Selectable light, dark, frosted-glass themes.
- Notifications: quota, pace, reset.
- Indefinite history with manual deletion; single account per provider; local-only storage.
- Very low resource consumption prioritized for gaming and training.
- Gemini and DeepSeek future providers.
- Astra 6.3 plans; Claude Opus implements after approval.
- Proposed numeric performance targets, tray, exact icon dimensions, polling cadence and alternative styles are not owner-approved.

## Round 3 — owner decisions
- Q13: Drag the entire vertical stack as one group; preserve relative positions.
- Q14: Automatically hide widget and suppress notifications during fullscreen games; continue monitoring. Restore visibility after exit, respecting prior manual visibility.
- Q15 was deferred in Round 3 and resolved in the 2026-12-12 owner responses above.
- Q16: User-adjustable icon size and spacing.
- Q17: User-configurable quota notification thresholds with sensible defaults.
- Q18: Both automatic and manual Low Resource Mode controls.

## Final workflow requirements (v0.6)
- Owner requires maintainable file organization, persistent progress/decision records and cross-agent handover to recover quickly in fresh chats.
- Codex/Astra must initialize a local Git repository safely; both agents must follow disciplined Git practices.
- Provide AGENTS.md and CLAUDE.md as shared/agent-specific instruction entry points. Shared workflow is version-controlled.
- Branch model subsequently approved above. Private remote (if desired), exact directory migration and review tooling remain recommendations; remote setup requires owner approval.
