# Decision queue

Rounds 1–3 and Q15 are settled. [Owner decisions](DECISIONS.md) also cover passive Claude observations and the local Git model. No outstanding questionnaire items. P identifiers below track research and plan choices.

## Needs owner review

| ID | Recommendation or evidence needed | When |
|---|---|---|
| P01 | Use accessible test tiers and synthetic variants per [provider qualification](PROVIDER_CAPABILITIES.md). Offer a manual display label for unknown plan. | Review with plan, qualify per release |
| P03 | Foreground and shell signals for fullscreen, conservative suppression, automatic power saving plus manual override. | Review with UI and performance plan |
| P04 | Default 75/90/100% consumed thresholds, configurable. Pace and reset rules require trusted windows. | Review with architecture |
| P05 | Retain compact verified quota changes indefinitely, support deletion. Defer export and raw analytics. | Review with privacy strategy |
| P06 | Native Windows prototype, initial Windows 11 x64 qualification, benchmark gates and adaptive intervals. | Review with architecture before coding |
| P07 | Per-user signed package, manual updates initially. Confirm supported Windows builds, distribution channel, publisher, licensing and signing arrangements. | Target before qualification, distribution before packaging |
| P10 | Stay local. If hosting is ever requested, propose private and confirm destination, visibility and permissions. | Only on explicit request |
| P11 | Keep canonical root requirements and designs, indexed references, locked dependencies and local Windows checks. | Plan review |
| P08 | Adjustable dual rings and three themes first. Additional layouts later. | Review with UI |

## Raised by P-004a, proposed in P-006

| ID | Proposal | When |
|---|---|---|
| P12 | Windows toasts with a per-user AppUserModelID for notifications | With P07 packaging |
| P13 | Codex helper mode: spawn per read or resident only while active, chosen by measurement | After I-000/I-004 |
| P14 | Claude Trusted-mode recency window for alerts, proposed 120 s | P-006 review |
| P15 | Optional once-per-minute GPU utilization sample to help Auto mode detect training | P-006 review |
| Q7 | **Owner decision.** Use the official client's local usage cache (`cachedUsageUtilization` in `~/.claude.json`, unofficial, read-only) as the primary Claude source, because the status line does not run in the VS Code panel. See the [I-000 report](project/reviews/2026-12-12-I-000-evidence.md). | Before P-005 |
| Q8 | Optional: retest the status line in a fresh VS Code panel conversation | Owner's choice |
| Q10 | **Owner decision.** Approve the P-007 per-provider refresh proposal: C1 gated off, C2/C3 event-driven, Claude interval options for C1 only, the 429 design, and Codex event-first with its own backoff. See [architecture](ARCHITECTURE.md) and the [onWatch review](project/reviews/2026-12-12-onwatch-review.md). | Before P-005 |
| Q11 | Should the owner contact Anthropic support or file a feature request for a documented usage interface or written permission? This is the only path to enabling C1. | Owner's choice |
| Q9 | **Owner decision.** Claude OAuth usage endpoint. Recommendation: do not adopt; reserve a slot for an official interface; optionally seek Anthropic's written permission. See the [assessment](project/reviews/2026-12-12-oauth-usage-endpoint.md). | Before P-005 |
| P16 | Codex discovery from versioned VS Code extension folders with an Authenticode check; helper peak gate on private memory, with total working set reported | P-006 review |

## Resolved or conditional

- P-004a owner responses (Q1–Q6), 2026-12-12: direction approved with targeted revisions. Trusted Single Account default, evidence-conditional fixed Claude cycles, plan-label precedence, milestones with resource gates throughout, I-000 authorized. See [decisions](DECISIONS.md).

- Q15 — owner selected left-click pin/unpin with a secondary menu on 2026-12-12. Design rationale belongs in the UI plan.
- P02 — passive Claude fallback accepted subject to F1–F5. Auth binding, scope, field stability, exact reset semantics, rate limits and process costs still require evidence. A failed gate returns to review.
- P09 — task branches → dev → main, with review and owner approval. See [Git workflow](GIT_WORKFLOW.md).

See [UI design](UI_DESIGN.md), [architecture](ARCHITECTURE.md), [security](SECURITY.md) and [benchmarks](PERFORMANCE_BENCHMARKS.md) for proposed defaults. Plan approval is a distinct decision tracked as P-005. No open research question grants implementation permission.
