# P-004a · Claude Opus independent review of the V1.0 plan

2026-12-12 · Claude Opus · Reviewed plan at `d3848ba` on `docs/p-001-v1-planning` (base `dev` = `b2fa913`). Review only. No implementation, prototypes, dependency installs, provider execution or credential access. This is a recommendation, not plan approval.

## 1. Executive summary

**Recommendation: do not approve the plan as-is. Approve it with targeted amendments, and start with a one-day, owner-assisted evidence spike before any harness or production work.**

Astra's plan is careful, honest about provider limits and strong on safety. The native Rust direction is right for an always-on widget. The architecture is sound, and I would keep most of it.

Three issues decide whether the product is worth building in this form, and the plan does not yet resolve them:

1. **The Claude data path may not run in the owner's actual workflow.** The status line is a terminal (CLI/TUI) feature. Claude Code's VS Code chat panel does not render it, and whether the panel even executes the command is unconfirmed. Usage in Claude Desktop or claude.ai never produces status-line input. If the owner mostly uses the VS Code panel, the Claude ring could stay empty.
2. **Under the current rules, Claude gets a display only.** The status-line JSON has no account identity and no observation timestamp. The plan withholds history, alerts, elapsed markers and pace without verified identity and freshness. Together, those rules mean Claude would *never* get quota alerts, reset alerts, pace alerts, history or the elapsed marker. That covers most of the owner-confirmed features. The P02 acceptance reads as an edge case, but in practice it is the permanent state.
3. **Claude window semantics are more knowable than the plan assumes.** Anthropic's support article says the five-hour period "starts when you send your first message, and your limit resets in full five hours later," and that the weekly limit resets "at a fixed time each week that is assigned to your account." These are fixed cycles, so an elapsed marker can be derived from `resets_at`. The plan suppresses it because the status-line page calls the window "rolling." The two Anthropic pages conflict, and a cheap empirical check resolves the conflict.

The plan is also heavy for a single-user personal widget: 15 tasks, 16 acceptance cases, 5 gates and a lab-grade benchmark protocol. I recommend internal milestones that get a useful daily driver running early, without dropping any confirmed requirement.

## 2. Evidence base

| Claim | Status | Source (fetched 2026-12-12) |
|---|---|---|
| Status line `rate_limits.five_hour` / `seven_day` have `used_percentage` (0–100) and `resets_at` (Unix seconds). These appear only for Pro/Max/Ultra (or a gateway), "only after the first API response in the session." Each "may be independently absent," and Claude Code "drops a window once its `resets_at` time passes." | **Verified** | [statusline](https://code.claude.com/docs/en/statusline) |
| The status-line JSON has `session_id`, `transcript_path` and `cwd`. It has **no** account email, user ID, org ID or observation timestamp. | **Verified** (absence) | same |
| The status line reruns on assistant messages, `/compact`, mode changes, `refreshInterval`, when `resets_at` is reached, and on cache expiry. It is debounced 300 ms. On Windows it runs through Git Bash, or PowerShell if Git Bash is absent. | **Verified** | same |
| The status-line page calls the five-hour window "rolling." The support article describes a fixed five-hour period from the first message and a fixed weekly reset per account. Verified Ultra has no five-hour limit. All Claude surfaces share the pool. | **Verified conflict** between Anthropic sources | [statusline](https://code.claude.com/docs/en/statusline), [usage limits article](https://support.claude.com/en/articles/11647753-how-do-usage-and-length-limits-work) |
| The VS Code extension does not render a custom status line. Whether it executes the command is unclear: issue #70497 (Jun 2026, v2.1.187, Windows) claims it does, and the issue was closed as not planned. | **Unverified / conflicting reports** | [issue #70497](https://github.com/anthropics/claude-code/issues/70497), [vscode-extension](https://code.claude.com/docs/en/vscode-extension) (no mention) |
| `claude auth status` outputs JSON by default with `authMethod` (`none`, `claude.ai`, `oauth_token`, `api_key`, …) and `configDirectory`. A subscription tier is **not documented** (community reports show an undocumented field). | **Verified** (tier undocumented) | [cli-reference](https://code.claude.com/docs/en/cli-reference) |
| Developers "may not collect, store, or intermediate Claude.ai credentials or session tokens." Reusing OAuth tokens to poll an independent usage endpoint is therefore off the table. | **Verified**. Astra was right. | [legal-and-compliance](https://code.claude.com/docs/en/legal-and-compliance) |
| No hook delivers rate-limit data. `/usage` is interactive only, with no print-mode support documented. | **Verified** (absence) | [hooks](https://code.claude.com/docs/en/hooks), [commands](https://code.claude.com/docs/en/commands) |
| The Codex app-server (stdio JSONL) has an `initialize` → `initialized` handshake. `account/read` (with `refreshToken`) returns `planType`, nullable `email`, `userId` and `workspaceRouting.chatgptAccountId`. `account/rateLimits/read` exists, and `account/rateLimits/updated` is "emitted whenever a user's ChatGPT rate limits change." Some methods are gated behind `experimentalApi`. No compatibility guarantee or call-rate guidance was found. | **Verified**. Astra's citation is valid; developers.openai.com redirects there. | [app-server](https://learn.chatgpt.com/docs/app-server), [README](https://github.com/openai/codex/blob/main/codex-rs/app-server/README.md) |
| The ChatGPT-path response fields (`rateLimitsByLimitId`, `primary`/`secondary`, `usedPercent`, `windowDurationMins`, `resetsAt`) are not described in the public prose. They come from the source and generated schema and from third-party clients. | **Partly verified**. The generated schema is per version. | same, plus `codex app-server generate-json-schema` (documented) |
| `account/rateLimits/read` calls the backend over the network. | **Likely, unverified** (from PR #5302 description) | [PR #5302](https://github.com/openai/codex/pull/5302) |

I did not run any client, inspect any credential store or read local Codex or Claude files.

## 3. What Astra got right

- **Honest data boundaries.** Unknown is never zero, account-wide quota stays separate from local telemetry, nothing is forecast without semantics, and unsupported metrics are named rather than promised.
- **Credential policy.** No token reuse, no scraping and no private endpoints. Anthropic's terms confirm this is required, not just cautious.
- **Codex read path.** The app-server is the right, documented, read-only surface. It supplies plan type and stable identity (`userId`, `chatgptAccountId`), so binding is achievable for Codex.
- **Native, event-driven process.** No browser, no web server and no render loop, and the widget hides in fullscreen. Tauri/WebView2 is correctly rejected for a permanent tiny surface.
- **Coordinator design.** A single state owner, connection generations, late-reply rejection, bounded queues, backoff and no catch-up bursts. This is the right shape and testable with fake clocks.
- **Alert idempotency.** Keys by binding/cycle/rule/threshold, reservation before dispatch, and no backlog on fullscreen exit.
- **Gated sequence.** Qualification before production adapters, plus explicit owner approvals.

## 4. Critical issues and implementation blockers

### B1 · Blocker · The Claude feed may not exist in the owner's workflow
- **Where:** [PROVIDER_CAPABILITIES.md](../../PROVIDER_CAPABILITIES.md) "Proposed read paths" item 2. [ARCHITECTURE.md](../../ARCHITECTURE.md) diagram.
- **Evidence:** The status line is documented for the terminal UI only. The VS Code docs never mention it, and an issue reports the panel doesn't render it while possibly still executing it. Claude Desktop and claude.ai do not run the user's status-line command.
- **Impact:** If the owner works mainly in the VS Code panel or Desktop, the Claude ring stays at "Waiting for Claude Code activity" while the quota is being spent. That is half the product.
- **Correction:** Make this the first thing verified, before I-001: the owner's real surfaces (terminal CLI, VS Code panel, Desktop) × whether `rate_limits` reaches a receiver. If only the terminal works, the owner decides whether V1.0 Claude support still has value.
- **Smallest verification:** With owner authorization, configure a throwaway status-line command that records only *which keys are present* and the receipt time (no values, no paths). Use Claude Code normally in each surface for a few minutes. (This is a disposable probe, not product code. It needs P-005 authorization.)

### B2 · Blocker (decision) · The current rules make Claude display-only, permanently
- **Where:** [PROVIDER_CAPABILITIES.md](../../PROVIDER_CAPABILITIES.md) items 3–4. [ARCHITECTURE.md](../../ARCHITECTURE.md) "Scheduling" last paragraph and "Notification rules". [DECISIONS.md](../../DECISIONS.md) P02.
- **Evidence:** The status-line JSON has no identity and no observation time (verified). The rules require both before history, alerts, elapsed marker or pace.
- **Impact:** The owner-confirmed notifications (quota, pace, reset), indefinite history and the Claude-style elapsed marker would never work for Claude. The owner may believe P02 restricts rare cases.
- **Why the strict rule is weaker than it looks:**
  - **Identity.** The owner already decided *one account per provider* on a single-user local machine. The binding machinery mostly protects against a scenario the owner ruled out. A practical substitute exists: attestation at connection, plus an `auth status` check (`authMethod`, `configDirectory`) at connection and on explicit diagnostics. A `session_id` change only signals a new session, not a new account.
  - **Freshness.** The receiver is invoked in real time, and the main trigger is a new assistant message, which follows an API response. Data received while Claude Code is actively in use is fresh to within seconds. Alerts matter most exactly then: you approach a limit *while working*. A rule like "alerts only from passive data received within N seconds of a status-line event, with values that changed or a session that is active" captures nearly all of the value.
  - **Replay.** `refreshInterval` ticks can repeat old values. Unchanged payloads should never advance "verified" freshness, and the setup can recommend no `refreshInterval` for the receiver.
- **Correction (for owner decision, Q2):** Allow an *attested* Claude binding. Record history on value changes, and allow quota alerts from recently received passive data, labeled "from your last Claude Code activity N min ago." Keep strict mode available as a setting.

### B3 · High · Claude cycles are documented as fixed; the elapsed marker and reset notices can be supported
- **Where:** [PROVIDER_CAPABILITIES.md](../../PROVIDER_CAPABILITIES.md) matrix "Values and reset" ("described as rolling") and item 4. [ARCHITECTURE.md](../../ARCHITECTURE.md) "Reconciliation" step 5 and the "Reset" notification rule.
- **Evidence:** The support article describes a fixed five-hour period starting at the first message and a fixed weekly reset time per account. The status-line page says "rolling." These are two Anthropic sources in conflict.
- **Impact:** The reference image the owner chose *is* Claude's own usage view, with an elapsed marker. The plan currently omits that marker for Claude. Reset notifications that require "fresh provider confirmation" never fire for a passive source unless the user happens to be working at reset time.
- **Correction:** Treat `start = resets_at − duration` as a derived fixed cycle, labeled as derived. Validate it empirically: within one window, `resets_at` must stay constant across observations. If it drifts, the window is rolling and the marker is suppressed. Add a "scheduled reset" notice at the provider-reported `resets_at`, worded as expected ("Claude 5-hour limit should have reset") rather than confirmed (Q3).
- **Smallest verification:** Record `resets_at` across a working session during the evidence spike, then check that it is stable and equal to first message + 5 h.

## 5. Technical risks and missing considerations

| Sev. | Finding | Evidence / where | Impact | Proposed correction | Smallest verification |
|---|---|---|---|---|---|
| High | **Codex executable trust rule vs. real Windows installs.** The plan requires an absolute trusted executable and rejects scripts and shims. A global npm install of Codex on Windows typically runs through `.cmd`/`.ps1` shims and a Node launcher. The VS Code extension bundles its own binary in a versioned folder that changes on update. | [SECURITY.md](../../SECURITY.md) "Executable substitution". *Assumption from general packaging knowledge, not verified for the current release.* | Either the common install is rejected, or enrollment breaks on every update. A Node launcher also adds tens of MB to the peak. | Resolve to the native binary behind the launcher. Re-resolve on version change and show a notice. Never invoke through a shell. | List the owner's installed Codex entry points (path types only) during the spike. |
| High | **Codex app-server schema stability.** The response fields are not in the public prose, some methods are experimental-gated and there is no compatibility guarantee. | [app-server](https://learn.chatgpt.com/docs/app-server) | Silent breakage after a Codex update. | Generate the JSON schema from the installed version (`codex app-server generate-json-schema`, local and offline) and derive fixtures from it. Use tolerant parsing, record the client version, and show "unsupported client version" rather than wrong numbers. | Run schema generation in the spike. Confirm that `account/rateLimits/read` works without `experimentalApi`. |
| High | **Codex helper start-up side effects and cost.** The app-server loads the user's Codex config. It is unknown whether it starts configured MCP servers, update checks or telemetry at init. Spawning per read means up to 30 launches an hour, each scanned by Defender. | Astra flagged this (F1). *Unverified.* | Hidden network or process cost, possibly a large peak. | Keep F1. Also compare a **persistent helper while "active"** (subscribe to `account/rateLimits/updated`, which is push rather than poll) against spawn-per-read. Choose by measurement. | One cold read and one warm read with process-tree and network counters. |
| High | **UI stack effort is concentrated in the wrong places.** Raw Win32 + Direct2D is ideal for the ring stack and popup. But hand-writing UI Automation COM providers and a full native settings UI is the largest schedule risk. Classic Win32 controls also won't look "Apple-inspired." The plan says "compositor-driven" but never names DirectComposition. | [ARCHITECTURE.md](../../ARCHITECTURE.md) "Technology decision". [UI_DESIGN.md](../../UI_DESIGN.md) | Months of accessibility and control work, or a settings window that clashes with the owner's visual direction. | Keep Rust. Use **DirectComposition** visuals for opacity and translation animations (near-zero CPU during motion) and Direct2D/DirectWrite for content. Use **AccessKit** (Rust, provides the Windows UIA adapter) instead of hand-written COM providers. Keep settings deliberately small and custom-drawn with the same toolkit, or evaluate **Slint** for the UI in the I-004 spike. WPF stays the fallback. | The I-004 spike measures idle working set, motion smoothness and Narrator output for the candidates. |
| High | **Frosted glass on a window that never activates.** The popup is non-activating by design. DWM system backdrops (Acrylic/Mica) can render their *inactive* fallback on inactive windows. | [UI_DESIGN.md](../../UI_DESIGN.md) "Appearance". *Unverified assumption.* | The glass theme may look like a flat tint. | Prototype in I-004 first. The plan's tinted-solid fallback already exists. Set expectations with the owner. | Show a non-activating popup with `DWMSBT_TRANSIENTWINDOW` on Windows 11 and observe it. |
| Med | **Claude receiver cost on the Claude Code side.** The receiver runs on every status-line update (each assistant message) through Git Bash or PowerShell. | [statusline](https://code.claude.com/docs/en/statusline) Windows section | A PowerShell receiver costs hundreds of ms and tens of MB per message. A console exe may flash windows (see #70497 focus issues). | The receiver must be a tiny native exe. It forwards a sanitized subset over the pipe, prints a status line immediately and exits in milliseconds. It never blocks if the widget is absent. Consider a sanitized last-snapshot file (allowlisted fields only) so the widget can show the last reading after it starts. | Time 100 receiver invocations in the spike. |
| Med | **No notification mechanism chosen.** Windows toasts need an AppUserModelID and a Start-menu shortcut for unpackaged apps, and they honor Do Not Disturb and game mode automatically. Custom notice windows need their own suppression logic. | [ARCHITECTURE.md](../../ARCHITECTURE.md) "Notification rules" (says "local nonactivating notices") | Rework at packaging time. Duplicate suppression logic. | Prefer system toasts with the AUMID registered by the per-user installer. Decide this together with P07. | Covered by I-013/I-015. |
| Med | **Fullscreen rationale and mechanics.** A topmost overlay over borderless games can prevent independent flip and add DWM composition cost. | [UI_DESIGN.md](../../UI_DESIGN.md) "Visibility, gaming and training" | Hiding with opacity 0 would still cost frames. | Require a real hide (`SW_HIDE`), not transparency, and state this rationale in the design. | WPR trace shows no widget presents while suppressed. |
| Med | **Plan detection for Claude is not documented.** `auth status` documents only `authMethod`. The tier field is undocumented. | [cli-reference](https://code.claude.com/docs/en/cli-reference) | The owner requirement "automatically detect plan" can't be met reliably for Claude. Codex is fine. | Either show "Unknown plan" plus a manual label (Astra's default), or read the undocumented field if present, labeled "detected (unofficial)" (Q4). | Spike: check the `auth status` output keys (names only). |
| Med | **Benchmark protocol is disproportionate.** It calls for ≥5 paired 30-min game and training runs per scenario with a ±1% p99 frame-time gate. Run-to-run noise in p99 frame time commonly exceeds 1%, so the gate will often be inconclusive. | [PERFORMANCE_BENCHMARKS.md](../../PERFORMANCE_BENCHMARKS.md) | Days of the owner's hardware time for an unreliable signal. | While fullscreen, gate on **deterministic proxies**: zero widget presents, zero paints, wakeups/min under a bound (WPR) and a helper-cost cap. Add one confirmatory game run and one training run. Keep the idle and peak gates. | Not applicable until a build exists. |
| Low | **Privacy machinery is heavier than the threat model.** It includes DPAPI-keyed pseudonyms and executable verification of pipe peers. | [SECURITY.md](../../SECURITY.md) | Extra code and tests for a single-user machine. | Keep the pipe ACL (cheap, valuable) and payload allowlists. Simplify identity storage to a random binding ID plus a locally salted hash. Drop peer-executable verification unless it is cheap. | None needed. |
| Low | **Training detection.** In practice "Auto" equals fullscreen or a power-saver signal. Training rarely triggers either. | [UI_DESIGN.md](../../UI_DESIGN.md) | Users expect Auto to cover training. | State this honestly in the UI. Optionally, a once-per-minute GPU-utilization counter sample is nearly free and is not a "continuous detector" (for discussion). | None needed. |
| Low | **Document redundancy and density.** The Round 3 decisions are repeated in 3–4 files, and the prose is compressed. | Root docs | Drift risk and slow owner review. | Consolidate after approval (Astra-owned). | None needed. |

**Data mixing, leakage, loss and false currency:**
- *Mixing* is low risk for Codex (stable IDs) and real for Claude only if the owner signs into different accounts. Attestation plus an `auth status` check on connect mitigates this.
- *Leakage:* the payload allowlists and the decision not to persist raw JSON are right. The status line carries `transcript_path` and `cwd`, and the receiver must drop them before IPC.
- *Loss:* coalescing writes for 60 s is fine. Alert reservations flush immediately.
- *False currency* is the real UX risk. Every value needs an always-visible age, and Claude must say "as of your last Claude Code activity."

**Indefinite history** is cheap: only change points are stored, so it amounts to a few MB a year. Deletion with `secure_delete` is adequate, with the documented SSD and backup caveat.

## 6. Architecture alternatives

| Area | Plan | My recommendation | Why |
|---|---|---|---|
| Language | Rust | **Keep Rust** | Smallest footprint, safe concurrency for the coordinator, good Windows bindings. |
| Widget rendering | Win32 + D2D, "compositor-driven" | Win32 + **DirectComposition** + D2D/DirectWrite | Smooth 120 Hz motion without CPU frame loops. Animations stop costing anything once settled. |
| Accessibility | Hand-written UIA providers | **AccessKit** | Removes the riskiest COM work. Maintained and used by several Rust UI toolkits. |
| Settings UI | Native controls | Small custom-drawn panel, or **Slint** if the spike favors it | Consistent minimalist look. Limit the scope of controls. |
| Codex | Spawn per read | Spawn per read **vs.** persistent-while-active with the `updated` notification, decided by measurement | Push notifications can beat polling on both freshness and cost. |
| Claude | Strict passive | Passive, **attested**, derived fixed cycles, recency-gated alerts | Delivers the owner's features honestly, within Anthropic's terms. |
| Notifications | Custom notices | **Windows toasts** with AUMID | Built-in DND/game-mode suppression, less code. |
| Storage | SQLite (rusqlite, bundled) | **Keep** | Transactions make deletion and migration safe. Small cost. |
| Rejected | — | Tauri/Electron, WPF with `AllowsTransparency` (software-rendered), any OAuth-token usage endpoint, transcript parsing (Codex rollouts or Claude JSONL) | Footprint, policy and privacy. |

## 7. Performance and UI/UX assessment

- **Targets are realistic for the widget itself.** A Rust/D2D tool window typically sits around 10–30 MB working set, so <50 MB idle is achievable. <0.5% CPU idle, <5 MB/h writes and a 100 ms popup first frame are all easy. This is an engineering estimate, not a measurement.
- **The peak (≤150 MB) depends entirely on the Codex helper** and how it is launched (native binary vs. Node launcher). That is unknown until the spike.
- **Smooth motion is compatible with low overhead** if animations run on DirectComposition: the compositor interpolates, and the app wakes only to start and stop. The proposed timings (110–180 ms, ease-out, no springs, interruptible) are tasteful and correct for an "Apple-like" feel. Animate the arc only on comparable fresh readings and snap otherwise. Agreed.
- **The UX risk is false freshness, not jank.** Make age prominent for Claude ("as of last Claude Code activity · 2 h ago"). Pair the muted arc with text.
- **Scope of V1.0 polish is large:** three themes, glass, motion, pin and hover, keyboard navigation, full UIA, multi-monitor DPI, size and spacing, three alert types and three resource modes. It is all owner-confirmed. The recommendation below sequences it rather than cutting it.

## 8. Recommended roadmap changes

1. **P-005: approve with amendments.** Record the owner's answers to Q1–Q6 below. Astra revises the affected provider, architecture and notification sections (targeted edits, not a rewrite).
2. **New I-000 · Evidence spike (owner-assisted, about 1 day, disposable, outside `src/`).** Covers:
   - Claude status-line presence per surface (B1)
   - `resets_at` stability (B3)
   - `auth status` key names
   - Codex entry-point types and offline schema generation
   - One authorized `account/read` plus `account/rateLimits/read` with process and network counters
   - Receiver invocation timing

   Record key names and timings only, no values. This replaces most of the "unknowns" in I-002/I-003 early and decides whether V1.0 is viable before any harness investment.
3. **Move the UI spike (I-004) in parallel with I-000:** DirectComposition reveal, glass on a non-activating window, AccessKit with Narrator, idle memory.
4. **Then I-001 fixtures, derived from the real shapes** observed in I-000 and the generated schema, not invented ones.
5. **Internal milestones** (no requirement dropped):
   - **M1 daily driver:** Codex plus Claude rings, popup with age and reset, auto-start, fullscreen hide, quota alerts, dark and light themes, minimal settings.
   - **M2 polish:** glass, full motion set, keyboard and UIA completeness, pace and reset alerts, Low Resource modes, history deletion UI, size and spacing.
   - **M3 hardening:** soak, benchmarks, packaging, release.

   The owner uses M1 daily, which is the best test there is.
6. **Benchmark protocol:** replace the ±1% frame-time gate with deterministic fullscreen proxies, plus one confirmatory run each for game and training.
7. **Testing additions:** property tests for quota and elapsed math and threshold crossing. Golden tests on generated Codex schema versions. A fake-provider dev mode to drive every UI state without accounts. A manual visual checklist per theme and DPI. (Automated pixel tests on Windows are brittle; don't gate on them.)

## 9. Questions requiring owner decision

1. **Where do you use Claude Code and Codex day to day?** Terminal CLI, the VS Code panel, Claude Desktop or the claude.ai web app? Is the Codex CLI installed, or only the VS Code extension? *This decides whether the Claude feed works at all (B1) and how Codex is launched.*
2. **Claude trust level.** (A) Strict, as planned: display only, no Claude history or alerts. (B) Attested single account: history on changes and quota alerts from recently received data, clearly labeled. *I recommend B with strict as a setting.*
3. **Claude cycles.** Show a derived elapsed marker and an "expected reset" notice from the provider's `resets_at`, after the spike confirms fixed cycles? *I recommend yes.*
4. **Claude plan label.** Read an undocumented local tier field if present, labeled "unofficial," or always show "Unknown plan" plus a manual label?
5. **Milestones and benchmarks.** Accept M1/M2/M3 sequencing and the proportionate benchmark protocol?
6. **Evidence spike.** Authorize I-000 on your machine using your installed clients and normal activity: no credential reads, no prompts sent for testing, disposable probes, recording key names and timings only?

## 10. Final recommendation

**Not ready for production implementation. Ready for P-005 approval with amendments, followed by the I-000 evidence spike.** The architecture, safety model and Rust direction are sound. The unresolved questions are about *data availability and trust semantics for Claude*. No amount of harness or domain code resolves them, and a day of owner-assisted observation does. If I-000 shows the Claude feed doesn't reach the owner's workflow, the right move is a scope conversation, not more engineering.

## Checks run and limitations

- `git status --short --branch`, `git log`, `git branch -a`, `git diff --stat dev..HEAD` confirmed a clean `docs/p-001-v1-planning` at `d3848ba`, with `dev`/`main` at `b2fa913`. All 27 changed planning files were read.
- Official pages were fetched on 2026-12-12 through a web-fetch helper: Claude Code statusline, cli-reference, legal-and-compliance, commands, hooks, vscode-extension and vs-code-settings. Also the Claude usage-limits support article, the Codex app-server docs and README, and GitHub issue #70497. Parts of the long Codex pages were read through a summary, so "not found" claims for those tails are weaker.
- No client was run, no credentials or local provider files were inspected and no measurements were taken. Footprint figures are estimates. The Codex launcher/shim behavior and the DWM inactive-backdrop behavior are assumptions to verify in I-000/I-004.
