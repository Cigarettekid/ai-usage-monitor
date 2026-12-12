# V1.0 architecture for owner review

Astra 6.3 · P-004 · 2026-12-12 · Proposal except for [owner decisions](DECISIONS.md). The [provider evidence](PROVIDER_CAPABILITIES.md) supports a bounded Codex reader and passive Claude input subject to qualification. Both fit a native event-driven process. There is no web server, browser, dashboard, service, model invocation or persistent provider agent in this design.

> **P-006 revision · Claude draft for Astra review · 2026-12-12.** Adds DirectComposition and AccessKit, a measured Codex helper mode, Trusted Single Account Mode for Claude, expected versus confirmed resets, and Windows toasts. Driven by the [P-004a review](project/reviews/2026-12-12-P-004a-claude-review.md) and [owner responses](DECISIONS.md).

## Technology decision

| Candidate | Benefits for this widget | Costs to validate |
|---|---|---|
| **Rust, Win32, Direct2D/DirectWrite** | Direct control over window activation, timers, child lifetime and paint. Native controls for settings. Small dependency surface possible. | Unsafe OS boundaries, COM and accessibility work, device loss and DPI handling. Native packaging and signing required. |
| C# with WPF | Mature Windows controls, accessibility and fast layout iteration. | Managed runtime, deployment choice, transparent-window drawing and idle footprint need measurement. First fallback if native delivery risk dominates. |
| Tauri with WebView2 | Familiar HTML layout, accessible standard controls, reusable styling. | Browser, renderer and utility processes, runtime servicing, IPC and focus boundaries. Glass and fullscreen still need native integration. Higher measurement risk for a tiny permanent surface. |

**Revision:** use **DirectComposition** visuals for opacity and translation transitions, so the compositor interpolates and the process wakes only at start and end. Use Direct2D/DirectWrite for content and [AccessKit](https://github.com/AccessKit/accesskit) as the UI Automation adapter instead of hand-written COM providers. Settings use a small custom-drawn surface in the same visual system. The I-004 spike may compare Slint for that surface. WPF stays the fallback. Validate glass on non-activating windows in I-004, because DWM backdrops may render their inactive fallback.

Recommend the first candidate for a measured prototype on supported Windows 11 x64 builds. Broader build and architecture coverage needs a test matrix. No performance ranking is proven. Abandon complexity that fails accessibility, cold-start or resource gates. Compare the same two-provider workload before switching stacks. [Direct2D overview](https://learn.microsoft.com/en-us/windows/win32/direct2d/direct2d-overview), [Rust for Windows](https://github.com/microsoft/windows-rs), [WebView2 processes](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/process-model) and [UI Automation providers](https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-providersoverview) reviewed 2026-12-12.

## Runtime boundaries

One interactive, standard-user instance per logon session. Duplicate launches signal the existing settings window. Start hidden until visibility and fullscreen state are known. Propose reversible per-user [Windows logon registration](https://learn.microsoft.com/en-us/windows/win32/setupapi/run-and-runonce-registry-keys) with a quoted trusted path. Respect OS disablement. Start without an IDE. No connected providers opens setup on deliberate launch. A proposed tray control remains available with zero icons.

    trusted Codex CLI ⇄ bounded stdio reader       optional Claude status-line receiver
                  ↓                                           ↓ local IPC
             adapter events → validation and binding → single state owner
                                                        ├─ immutable view → native UI
    OS signals and user actions → scheduler ────────────┤
                                                        └─ local writer → alert decisions

- UI thread owns windows, tray, accessibility and device resources. Paint invalidated regions on changes only. Recreate resources after device loss. Use a cheap solid fallback during faults.
- Prefer compositor-driven opacity and translation for short visible transitions. Redraw changing arcs only while necessary. Keep one cancellable transition per property, driven by monotonic elapsed time. Stop frame callbacks on completion, reduced motion, hiding or device loss. Presentation never changes the verified model, input timing or alert logic.
- Coordinator serializes state transitions, deduplicates requests and schedules the next due event. Background work never waits on the UI. Bounded queues coalesce paints and redundant reads. Overflow invalidates continuity and requires resynchronization before alerts.
- Codex helper mode is chosen by I-000/I-004 measurement: spawn per read, or a helper that stays resident only while the user is active and listens for `account/rateLimits/updated`. Either way the helper is closed in idle, reduced and fullscreen states unless measurement shows a lower total cost.
- At most one read per provider, one heavy helper at a time. Bounded worker I/O, cancellation and shutdown deadlines. Cancel owned work on disconnect, user switch or exit. Increment a connection generation and reject late replies. Release helper, pipe, tray and device handles. No catch-up loop.
- One local writer applies observations and alert keys transactionally. Dispatch notifications only after durable reservation. On storage failure continue live display with an explicit warning and suppress unrecordable alerts. See [storage and security](SECURITY.md).

## Adapter contract and normalized records

| Contract | Inputs and outputs |
|---|---|
| Describe | Stable provider ID, adapter/schema version, supported auth, pull or passive, possible scopes and optional features. Capabilities are refined per connection. |
| Connect / disconnect | User-selected trusted client and profile → opaque binding, generation and plan evidence or actionable state. No login tokens in the contract. Disconnect invalidates the generation without erasing prior history. |
| Read / receive | Reason, generation, deadline and cancellation → snapshot, partial update, unchanged, retry-after, auth required, unsupported, malformed, transient failure or cancelled. Passive adapters never turn refresh into network work. |
| Snapshot | Provider, binding, generation, source and version, request sequence, received UTC, optional source observation UTC, last verified success, completeness and per-field evidence. Keep local monotonic deadlines separate. |
| Plan evidence | Optional tier label, detected/manual/unknown, source, validity and verification time. Preserve unknown future labels safely. Manual selection never grants capability. |
| Limit | Bucket ID, slot, model or pool, kind, duration, window semantics (fixed/rolling/dynamic/unknown), optional start/end UTC, provider window ID, used percent or verified remaining percent, optional credit quantity and unit. Scope (account/seat/workspace/local/unknown), freshness and provenance travel with each value. |

Provider adapters never draw, bill, alert or write history. Future Gemini and DeepSeek adapters would implement these contracts and supply evidence and fixtures before activation. No placeholder integrations in V1.0.

### Reconciliation and time

1. Validate finite numbers and bounds, units, schema, binding and generation before merging. Convert verified remaining percent to 100 minus remaining. Reject contradictory fields, impossible times and unsolicited account changes. Keep the unaffected provider usable.
2. Key by provider, verified binding, bucket, slot and model. Keep provider cycle ID if reliable, otherwise a proven fixed-cycle boundary. Neither a label nor the order of entries identifies a cycle. A shifted rolling reset is insufficient. Apply a complete snapshot atomically. Missing fields become unavailable. A partial event affects named keys only and cannot refresh other windows.
3. Reject late sequence numbers and older trusted observations. Quarantine conflicts without reliable ordering. Identical snapshots from a successful new authoritative read may advance freshness, with no history duplicate. Replayed passive data cannot advance verification. Treat a decrease within a cycle as a possible correction, never automatic proof of reset.
4. At or past reset expire the value and request one eligible recheck. Show awaiting confirmation. Never synthesize zero. Store UTC instants, localize at display including zone, recompute on resume, clock jump and zone change. After sleep invalidate elapsed deadlines and reassess freshness before notifying.
5. With trusted fixed boundaries, elapsed percent = clamp(100 × (now − start) / (end − start), 0, 100). Require end > start. Derive start from end minus duration only for a verified fixed cycle. For rolling or uncertain periods show available reset and omit elapsed and pace. A plan or binding transition cancels old comparisons.

## Scheduling proposal

| State | Codex eligible read interval | Claude |
|---|---|---|
| Recent interaction or verified change within 10 min | 2 min | Listen only |
| Idle, including manually hidden | 10 min | Listen only |
| Low Resource Mode or fullscreen | 20 min | Listen only, no extra timer |
| Manual or resume | One coalesced request if due under limits | Recheck listener state only |

These are initial local budgets, not provider rate guarantees. Floor between starts is 60 s normally and 5 min in reduced mode, including manual attempts. Normal scheduled reads honor the full interval. Add up to 10% positive jitter. Cap at 30 starts per rolling hour normally and 6 in reduced mode. A transition into reduced mode honors prior starts. Set an initial 10 s total deadline. On transient failure retry no sooner than the larger of the floor and 1, 2, 4, 8, 16, then 30 min with jitter. Honor any longer provider delay. Pause on auth, denial, persistent schema mismatch or unsupported client until intervention. Offline waits for a connectivity signal. No bypass on hover, reconnect spam or reset.

Mark stale immediately on failed verification, expiry or ambiguous binding. Otherwise expire pull freshness after twice the interval used at success plus 30 s. Never extend an existing deadline by entering a slower mode. A passive observation with provable observation time and identity may be current for at most 5 min. Otherwise label it unverified with receipt age only. Unknown observation age cannot be repaired by a local receipt timestamp.

**Trusted Single Account Mode (default for Claude).** A status-line event whose values changed, or which arrives during an active session, counts as observed at receipt. A payload identical to the previous one never advances verified freshness. The display always shows "as of last Claude Code activity" with its age. Strict Mode keeps the rule above.

## Notification rules proposed for review

- Only compare consecutive fresh, verified observations with stable identity, scope and comparable semantics. Seed silently after initial connection, setting changes, source gaps or reconnection. No pace or quota alert without stable cycle identity.
- Default quota crossings at 75, 90 and 100% consumed, editable and deduplicated in (0,100]. A jump emits the highest crossed threshold once and marks lower crossings handled. Corrections cannot re-arm the same threshold.
- Pace requires a trusted elapsed marker, at least 10% elapsed and consumption at least 20 percentage points ahead on two verified samples at least 2 min apart. Send at most once per cycle. This is a linear comparison, never a prediction.
- **Expected reset** (owner Q3): for a window verified as a fixed cycle, notify at the provider-reported resets_at, worded as expected ("should have reset"). Notify once per cycle, never for rolling or unknown windows, and never if the binding changed. A later fresh observation marks it confirmed without a second notice, or reports a mismatch.
- **Confirmed reset** requires fresh provider confirmation of the next cycle after a known boundary or an explicit reset event. A previously verified adjacent cycle may be used for reset confirmation through one scheduled refresh plus jitter after expiry, unless interrupted by sleep, errors or identity change. Suppress repeat resets for 10 min per bucket. Never notify on a timer alone.
- Persist idempotency keys by binding, bucket, cycle, rule and threshold. If several fire together, group by provider, prioritize reset then quota then pace. Suppressed events are consumed silently. No backlog on fullscreen exit. Recheck suppression immediately before showing. Use Windows toast notifications under the app's AppUserModelID, registered through a per-user Start-menu shortcut. They respect Do Not Disturb and game mode. Keep text minimal and keep a keyboard-readable equivalent. In Trusted Single Account Mode, Claude quota alerts require an observation received within the recency window (proposed 120 s). Strict Mode sends no Claude alerts.

See [UI design](UI_DESIGN.md), [benchmark protocol](PERFORMANCE_BENCHMARKS.md) and [acceptance cases](ACCEPTANCE_CRITERIA.md) for observable behavior.

## P-007 proposal · Per-provider collection and refresh

> **Proposal pending owner approval (2026-12-12).** Nothing here is approved behavior. The Claude usage-endpoint source stays **disabled behind an authorization gate**, and no authentication mechanism is implemented. Evidence: [OAuth endpoint assessment](project/reviews/2026-12-12-oauth-usage-endpoint.md), [onWatch review](project/reviews/2026-12-12-onwatch-review.md), [I-000](project/reviews/2026-12-12-I-000-evidence.md).

### Independence

Each provider owns its **scheduler task, connection state machine, refresh settings, error counters, cooldown and circuit breaker**. The coordinator remains the single owner of displayed state, but never shares timers, budgets or cooldowns across providers. A Claude breaker opening has no effect on Codex, and the reverse holds too. The only shared resource is the database writer, which is bounded and non-blocking for schedulers.

Connection states shown per provider: **Live** (fresh from the primary source), **Cached** (fallback source, with age), **Stale** (past freshness), **Rate limited** (until a time), **Paused** (action needed: sign in, authorize, client missing), **Offline**, **Unsupported**.

### Claude sources and selection

| Source | Trigger | Cost | Status |
|---|---|---|---|
| C1 · Usage endpoint (`api/oauth/usage`) | Interval scheduler (below) | Network request on the user's token | **Gate: Not authorized.** It cannot be enabled until an authorization record exists (see the gate below). |
| C2 · Official client cache (`cachedUsageUtilization`) | File-change notification on `~/.claude.json` (ReadDirectoryChangesW), debounced 2 s. No polling. | A file read on change only | Pending owner Q7 |
| C3 · Status line receiver | Event from Claude Code (terminal CLI) | Native receiver per event | Approved design (P-006) |

**Selection:** choose the newest observation by `observedAt`. Sources only count within the current binding: C2's `accountUuid` must match the binding, and C1 must report the same account. A C1 read is skipped when C2 or C3 already holds an observation newer than the configured interval ("cache-first"). This avoids competing with the official client for the same per-token budget.

**Authorization gate for C1:** enabling C1 requires a recorded owner decision citing one of the following:
- Anthropic documentation of the endpoint or a monitoring scope;
- a documented local command (for example a JSON usage command);
- written permission from Anthropic.

Even then, C1 must:
- read the token **read-only, in memory**, at request time;
- **never refresh, rotate, write, back up or log it**;
- never impersonate a client User-Agent or client ID;
- on 401/403 enter **Paused · "Open Claude Code to renew sign-in"**, and resume only when the credential file changes (file event), never on a timer.

### Claude refresh interval (applies to C1 only)

Options: **1, 3, 5 (default), 10, 15, 30 min, or Manual only**. C2 and C3 are event-driven and unaffected.

Settings text: *"Shorter intervals make rate limiting (HTTP 429) more likely. No interval is known to be safe. Reports show the endpoint rate-limiting even at long intervals. When limited, the widget shows cached data and waits automatically."* The 1 and 3 minute options carry an extra warning. The effective interval can be longer than the chosen one during cooldown, and the UI shows it.

A local budget caps C1 at the lesser of 1 request per interval and **12 per rolling hour**, including manual refreshes. Add 0–10% positive jitter to every scheduled time. After sleep or resume there is no catch-up: the next attempt waits for one full interval plus jitter, and never comes earlier than any cooldown.

### Claude 429 prevention and recovery (C1)

1. **Single flight and deduplication.** At most one C1 request is in flight. Scheduled, manual and resume triggers that arrive while a request is pending, or within the minimum spacing (60 s), coalesce into that request's result.
2. **Retry-After.** Parse delta-seconds or an HTTP-date, clamped to 1 min–24 h. Cooldown = max(Retry-After, backoff).
3. **Backoff with jitter.** backoff(n) = min(6 h, max(interval, 5 min) × 2^(n−1)) with equal jitter: half the backoff fixed plus a random amount up to the other half. n counts consecutive 429/5xx/timeouts.
4. **Circuit breaker.**
   - Closed → **Open** after 3 consecutive failures within 30 min, or one 429 carrying Retry-After over 15 min.
   - Open: no requests until the cooldown ends.
   - Then **Half-open**: exactly one probe. Success → Closed: reset n and return to the configured interval. Failure → Open with n+1.
   - Breaker state, n and the cooldown deadline are **persisted**, so a restart cannot reset limits or cause a burst.
5. **Auth errors are not rate limits.** 401/403 → Paused (see the gate above). No retries.
6. **Manual refresh** is disabled while Open or within the minimum spacing. The menu shows "Rate limited · next try 14:32". In Half-open, a manual refresh becomes the probe. Manual requests count against the hourly budget.
7. **Fallback.** While Open or Paused, display C2/C3 data as **Cached** with source and age. Rings use the stale style when past freshness. Never show 0% for missing data.
8. **Automatic recovery.** The probe runs at the cooldown deadline, with no user action needed. On success a short "Live again" state change is shown, with no notification.
9. **Forbidden:** token rotation to escape a 429, alternate tokens, cookies, parallel retries, or ignoring Retry-After.

### Codex collection (independent)

- **Preferred: event-driven.** While the user is active, keep one app-server session open and subscribe to `account/rateLimits/updated`. Apply notifications as partial updates. Close the session when idle, reduced or fullscreen (resource gate). **Open question for I-002:** does the notification fire for usage made by *other* Codex processes (the VS Code extension's own server)? If not, notifications only cover our own session, which never runs turns, so event-driven mode adds nothing.
- **Fallback: on-demand reads** with the existing Codex cadence (2 min active, 10 min idle, 20 min reduced), a floor and a cap. This uses Codex's **own** backoff: JSON-RPC errors, process failures and `-32001` overload back off 1→30 min with jitter, and auth errors pause until account state changes.
- Codex never inherits Claude's interval options, cooldown or breaker. Its settings expose "Automatic (recommended)" or "Manual only".
- Allowlist: initialize, initialized, account/read, account/rateLimits/read, plus the update notification. Every other method is rejected (I-000 found mutating account methods).
