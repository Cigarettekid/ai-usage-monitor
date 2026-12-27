# Decision queue

Rounds 1–3 and Q15 are settled. [Owner decisions](DECISIONS.md) also cover passive Claude observations and the local Git model. No outstanding questionnaire items. P identifiers below track research and plan choices.

## Needs owner review

| ID | Recommendation or evidence needed | When |
|---|---|---|
| P-008 | The owner cancelled G0. The [suggested preview choices](project/reviews/2026-12-17-P-008-astra.md#suggested-answers) cover group, interval, tray, visibility and mark. Evaluate these during normal use. | I-016 preview feedback |
| I-000b.1 | If Desktop alone cannot refresh, may the widget offer a separately installed, signed-in Claude Code CLI for automatic refresh? Test Desktop independently first. | Before implementing the [client parity plan](IMPLEMENTATION_PLAN.md) |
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
| Q8 | Optional: retest the status line in a fresh VS Code panel conversation | Owner's choice |
| P16 | Codex discovery from versioned VS Code extension folders with an Authenticode check; helper peak gate on private memory, with total working set reported | P-006 review |

## Resolved or conditional

- Q7, Q9, Q10 (with revisions) and Q11 resolved 2026-12-12. See [decisions](DECISIONS.md). P-007 revision 2 [reviewed by Astra](project/reviews/2026-12-12-P-007-astra.md), awaiting owner approval.

- P-004a owner responses (Q1–Q6), 2026-12-12: direction approved with targeted revisions. Trusted Single Account default, evidence-conditional fixed Claude cycles, plan-label precedence, milestones with resource gates throughout, I-000 authorized. See [decisions](DECISIONS.md).

- Q15 — owner selected left-click pin/unpin with a secondary menu on 2026-12-12. Design rationale belongs in the UI plan.
- P02 — passive Claude fallback accepted subject to F1–F5. Auth binding, scope, field stability, exact reset semantics, rate limits and process costs still require evidence. A failed gate returns to review.
- P09 — task branches → dev → main, with review and owner approval. See [Git workflow](GIT_WORKFLOW.md).

See [UI design](UI_DESIGN.md), [architecture](ARCHITECTURE.md), [security](SECURITY.md) and [benchmarks](PERFORMANCE_BENCHMARKS.md) for proposed defaults. Plan approval is a distinct decision tracked as P-005. No open research question grants implementation permission.
