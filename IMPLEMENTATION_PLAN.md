# Claude Opus implementation roadmap

P-004 · Draft for owner review · 2026-12-12. **Stop before I-001 until explicit plan approval is recorded.** The accepted Q15, P02 and P09 decisions do not authorize coding. The [ledger](project/TASKS.md) is authoritative for status. This document defines task scope.

> **P-006 revision · Claude draft for Astra review · 2026-12-12.** Adds I-000, the M1–M3 milestones and per-milestone resource gates (owner Q5). It moves the UI spike earlier and derives fixtures from observed shapes. Production remains blocked until the revised plan and I-000 results are approved.

## I-000 · Evidence check (owner-authorized 2026-12-12, Q6)

Disposable probes kept outside `src/` and outside the repository. Uses the owner's installed clients and ordinary activity only. No credential reads, no prompts sent for testing, no extra quota use and no conversation content. Record key names, value types, timings and resets_at stability. Never record identity values, paths or transcripts. Restore every changed setting byte-for-byte.

1. **Claude status line in the VS Code panel:** does a configured status-line command run, and does `rate_limits` arrive? Record receipt counts and key presence per surface.
2. **Claude cycle semantics:** is resets_at stable within a window, and does it equal first activity + 5 h?
3. **Claude plan and identity metadata:** key names of `claude auth status` output from the official client, with values withheld except authMethod.
4. **Codex entry points:** installed launcher and binary types, version, and offline `app-server generate-json-schema` field names for account and rate-limit messages.
5. **Codex read:** one authorized `account/read` (refreshToken false) plus `account/rateLimits/read`. Record field names, window durations, process tree, duration and peak memory. No threads or turns.
6. **Receiver cost:** invocation frequency and latency of the probe during ordinary use.

Report in `project/reviews/` with commands, environment versions, results, limitations and the feasibility implications. The owner and Astra review it together with the revised plan.

## I-000b.1 · Claude client parity proposal

1. Test the [Windows client matrix](PROVIDER_CAPABILITIES.md#claude-on-windows--2026-12-13) on isolated profiles. Start with Desktop alone. With widget scheduling set to Manual, compare the Claude detail before and after opening Settings → Usage. Wait for file events and reopen the widget once to check startup reading. Repeat separately with the local Code tab if it offers a usage command. Record only client version, mode, presence of windows, whether the reading advanced and whether values agreed. Do not submit prompts or collect account files.
2. Test a native CLI alone via interactive `/usage`, then alongside Desktop on the same subscription. Verify command compatibility and no inference before any unattended refresh. If Desktop alone has no supported refresh, report that limitation separately and propose the CLI as a companion. Do not install clients automatically.
3. After approval, extend the preview launcher behind the existing provider interface. Use trusted absolute native executable paths, validate publisher and qualified version, reject shell scripts and unrelated PATH matches. Use the same timeout, no persistence, no tools and neutral working directory. Keep one request in flight and respect I-004r cooldowns. Add actionable messages for missing client, missing reading, unchanged reading and failure.
4. Exercise A22 and A18–A21, including a regression run with VS Code and an independent Codex schedule. Measure idle and refresh costs including helpers. No new resident service, webview or dependency proposed. Keep release claims specific to tested setups.

## I-000b · Claude client-cache behavior (owner Q10.3)

Passive observation with a disposable watcher outside the repository. It records only `fetchedAtMs`, window percentages, `resets_at` and a salted account hash, on each file change. No credentials, no conversation content, no extra AI requests. The owner performs ordinary steps and notes the time:
1. normal use in one VS Code window;
2. usage in a second VS Code window;
3. usage in claude.ai in a browser or on another device;
4. opening the panel's usage view or `/usage`;
5. VS Code closed for a period;
6. crossing a 5-hour reset.

Report: refresh triggers and typical age; whether other-window, browser or device usage appears, and when; behavior while closed; behavior at reset. Shapes the C2 freshness labels and the I-003 qualification.

## Milestones

| Milestone | Content | Resource gate (always on, owner Q5) |
|---|---|---|
| **M1 · Daily driver** | Codex and Claude rings, popup with age, reset and scope, auto-start, fullscreen hide, quota alerts, Light and Dark themes, minimal settings, Trusted and Strict modes, single-account history segments. | Idle summed working set, idle CPU, wakeups per minute, zero paints while hidden, and helper peak measured on every merge to dev with a short scripted check. A regression blocks the merge. |
| **M2 · Polish** | Glass, full motion set, keyboard and UI Automation completeness, pace and expected-reset alerts, Low Resource modes, history deletion UI, size and spacing. | The same check, plus motion frame pacing and return to idle. |
| **M3 · Hardening** | Soak, full benchmark protocol, packaging, upgrade and uninstall, release review. | The full [benchmark protocol](PERFORMANCE_BENCHMARKS.md). |

## Approval and feasibility gates

**First, P-004a.** Claude independently [reviews the plan](docs/CLAUDE_REVIEW.md) and presents findings to the owner. Stop for discussion before P-005, even if the recommendation is to proceed.

1. **P-005** — review the proposed stack, target Windows coverage, trust model, cadence, UI defaults, history and [measurement gates](PERFORMANCE_BENCHMARKS.md). Record owner disposition against a specific plan revision in [decisions](DECISIONS.md). Resolve material changes before proceeding. Review the planning branch into dev separately under [Git workflow](GIT_WORKFLOW.md).
2. **Qualification only** — after approval, Claude starts from reviewed dev and builds isolated disposable test harnesses and fixtures. Verify P02 limitations, privacy and resource feasibility before writing any production adapter or shell. No user-specific configuration changes or live access without appropriate authorization. Use existing normal activity only.
3. **Production gate** — Astra reviews [F1–F5](PROVIDER_CAPABILITIES.md) evidence including the native baseline. A failed or inconclusive critical path returns to the owner for a revised scope or design. Do not ship static placeholders, change stacks silently or count unsupported account monitoring as working.
4. **Release gate** — independent acceptance review, resource evidence, issue dispositions and explicit owner release approval. No remote, CI service or publication implied.

## Small increments

IDs map to [acceptance tests](ACCEPTANCE_CRITERIA.md). Each row has a separate review boundary. A task can be split further with linked ledger entries. Keep fixtures and test seams alongside the first change that needs them.

| ID | Deliverable and exit evidence | Tests |
|---|---|---|
| I-000 | Owner-assisted evidence check, described above. Disposable, outside the repository. | Evidence report, B1/B3 resolution |
| I-001 | Qualification harness built from shapes observed in I-000 and the generated Codex schema, with fake transport, deterministic clocks, synthetic valid, partial, duplicate, conflicting and malicious input. Confirm Windows toolchain and dependency review. | A02–A07, A14 fixture baseline |
| I-002 | Codex read-only qualification report. Check login type, plan, buckets, context identity, stale/reset handling, helper lifetime, network and parity. | F1–F4, A02, A06, A14 |
| I-003 | Passive Claude qualification report. Test absent and repeated windows, existing status configuration, session isolation, spoofing and age limits. | F1–F4, A03, A06, A14 |
| I-004 | Disposable native window spike, runnable in parallel with I-001: DirectComposition reveal, glass on a non-activating window, AccessKit with Narrator, popup motion, DPI and idle memory. Measure both helpers and cold versus quiescent costs. Record feasibility decision. | F5, A09, A12, A12a, A15 early measurements |
| I-005 | Production boundary begins only after feasibility review. Implement pure normalized types, binding generation, deduplication, freshness and reset math. | A02–A06 |
| I-005a | Reusable resilience components: PullScheduler, RequestBudget, RetryPolicy, CircuitBreaker, SourceSelector. Provider-neutral, one instance per source. | A18–A19 |
| I-006 | Cancellable adapter interfaces, scripted fake provider and single coordinator with backoff, rate limits and reduced-mode policy. | A06–A07 |
| I-007 | Minimal persisted settings, local history, migration, size and error reporting, deletion and alert reservation store. | A06, A13–A14 |
| I-008 | Qualified Codex reader behind explicit enrollment. No generic model client. | A02, A05–A07, A14 |
| I-009 | Claude client-cache watcher (primary) and passive status-line receiver. Connection diagnostics. Document opt-in, conflicts and removal. No endpoint client. | A03, A06–A07, A14, A21 |
| I-010 | Native startup, single instance, tray proposal, connection settings, display lifecycle, manual visibility and safe exit. Apply the shared visual system to setup and settings. | A01, A13 |
| I-011 | Rings, dynamic detail rows, elapsed marker, themes, positioning, group drag, pin/menu mapping, accessible motion and UI Automation. Review visual consistency and interrupted transitions. | A04, A08–A09, A12, A12a |
| I-012 | Fullscreen, lock, resume, automatic resource mode, overrides, recovery and monitoring continuity. | A05, A07, A10 |
| I-013 | Configurable quota crossings, pace and reset rules, deduplication and final suppression checks. | A05–A06, A10–A11 |
| I-014 | Integrate and profile complete workloads, including A12a motion checks. Correct failures, repeat checks and document unsupported combinations. | A01–A15 |
| I-015 | Approved delivery format, dependency inventory, install and upgrade rehearsal, signed candidate and release review. | A16 plus affected regression cases |

## Eight metric categories

| Metric | V1.0 collection and display | Later work and evidence required |
|---|---|---|
| 1. Remaining quota | Verified bucket percentage, used rings, remaining in popup. Account, seat, workspace or unknown per evidence. | Broader approved provider limits and comparisons. |
| 2. Reset countdown | Provider instant, localized label and trusted elapsed marker where possible. | Additional cycle-specific views with verified semantics. |
| 3. Input/output/cache tokens | No transcript collection or new token logging. Context occupancy is not cumulative usage. | Opt-in local session deltas only with deduplication and clear coverage. Separate cache read/write from totals without double counting. |
| 4. Costs | No inferred bills. Label reported balances in their own units. | Actual charges only with authorized billing evidence. Separate subscription fee, provider estimates and hypothetical API equivalents with dated pricing, currency and coverage. |
| 5. By model | Show supplied model-specific quotas separately from general rings. | Model token/cost aggregation only when trustworthy non-overlapping events exist. |
| 6. By project | No paths, project names, code or inferred attribution. | Explicit opt-in, local pseudonymous mapping and privacy review. No account-wide extrapolation. |
| 7. History and charts | Compact verified local change history, indefinite retention and manual deletion. No charts. | Authorized local analytics UI later. Show gaps and provenance, revisit export separately. |
| 8. Predicted exhaustion | Linear pace notices only. | Require known cycle, sufficient independent samples, uncertainty and backtesting. Suppress unreliable forecasts. |

Dashboard, additional providers, automatic update service, remote sync, cross-WSL aggregation and detailed analytics remain outside V1.0. No directories or dependencies for later features.

## Repository and review discipline

Preserve root specifications and [index](docs/INDEX.md). Use project/ for state, project/reviews/ for evidence and project/handoffs/ for archived milestones. After approval only, propose src/ modules for domain, providers, scheduler, storage, platform and UI, tests/fixtures/ for synthetic JSON, tests/ for integration and packaging/ for reviewed release inputs. Keep generated artifacts and traces outside Git.

Each task starts on a fresh branch from reviewed dev. Update ledger and handover at boundaries. Record exact commands and failed checks. Proposed Rust checks after scaffolding are cargo fmt --all -- --check, cargo clippy --locked --all-targets -- -D warnings, cargo test --locked and cargo build --release --locked. Add dependency audit, Windows UI smoke and fixture privacy scans. These commands have not been run. Manual qualification stays separate from any future CI.
