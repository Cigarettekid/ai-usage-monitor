# Task ledger

Status is tracked here. See [scope by task](../IMPLEMENTATION_PLAN.md) and [acceptance cases](../ACCEPTANCE_CRITERIA.md). DONE for research means documentation evidence only.

| ID | Task | Owner | Depends on | Status | Acceptance |
|---|---|---|---|---|---|
| P-001 | Local bootstrap | Astra | — | DONE | b179113, no remote |
| P-002 | Provider research | Astra | P-001 | DONE | [Capability matrix](../PROVIDER_CAPABILITIES.md), live checks pending |
| P-003 | Q15 discussion | Astra/owner | P-001 | DONE | [Owner resolutions](../DECISIONS.md) in e1ba4d7 |
| P-004 | Design, smooth motion and roadmap | Astra | P-002, P-003 | DONE | [Plan package](../docs/INDEX.md) and acceptance coverage |
| P-004a | [Independent pre-implementation review](../docs/CLAUDE_REVIEW.md) | Claude | P-004 draft | DONE | [Findings](reviews/2026-12-12-P-004a-claude-review.md); owner responses in [decisions](../DECISIONS.md) |
| P-006 | Targeted plan revision from P-004a | Claude draft, Astra review | P-004a | DONE | Branch docs/p-006-plan-revision; [Astra handoff](handoffs/2026-12-12-P-006.md) |
| P-007 | Per-provider refresh, revision 2 | Claude draft, Astra review | P-006, owner Q10 | DONE | Branch docs/p-007-provider-refresh; [Astra handoff](handoffs/2026-12-12-P-007.md) |
| P-008 | Gemini as a third provider: feasibility and [provider plan](handoffs/2026-12-17-P-008-gemini-provider-plan.md) | Claude draft, Astra review | Owner P0 2026-12-17 | DONE | [Probe](reviews/2026-12-17-gemini-feasibility.md) and [independent review](reviews/2026-12-17-P-008-astra.md). [Owner cancelled G0](../DECISIONS.md) and requested implementation for normal use. Long-term behavior remains unverified. |
| I-000b.1 | Desktop and native CLI parity for Claude | Astra | I-000b | BLOCKED | **Deferred by the owner 2026-12-17** (incomplete; future development). Evidence so far: a Desktop-only PC showed an old reading that Desktop use never updated, and Refresh can't run without the VS Code extension. Step A and Step B are ready in the local test guide but not run. [Plan](../IMPLEMENTATION_PLAN.md) and [A22](../ACCEPTANCE_CRITERIA.md) drafted, not approved. |
| I-000b | Claude client-cache behavior | Claude + owner | Q6, Q10.3 | IN_PROGRESS | Step 3 confirmed 2026-12-12: opening /usage refreshed the cache (fetch 18:43:34 → 20:15:08 UTC, 5 h 22.1 → 56.9%). Second refresh 21:16:30 UTC also owner-triggered by /usage (5 h 84.4%); no automatic refresh observed yet. Codex 5 h resetsAt stable (fixed window). Reset crossing pending (Claude 22:20, Codex 23:17:47 UTC) |
| I-000 | Owner-assisted evidence check | Claude | Owner Q6 authorization | DONE | [Evidence report](reviews/2026-12-12-I-000-evidence.md); Q7 resolved |
| P-005 | Owner plan approval | Owner | P-006, P-007, I-000 | DONE | Approved revision 5fc75fd ([decisions](../DECISIONS.md)) |
| I-001 | Qualification setup from observed shapes | Claude | P-005, I-000, reviewed dev | REVIEW | 17a698a on feat/I-001-qualification; 41 tests, clippy clean; [results](reviews/2026-12-12-I-001-results.md) |
| I-002 | Codex qualification | Claude | I-001 | BLOCKED | F1–F4 Codex |
| I-003 | Claude qualification | Claude | I-001 | BLOCKED | F1–F4 Claude |
| I-004 | Native UI spike and viability review | Claude/Astra | P-005, I-000; parallel with I-001–I-003 | IN_PROGRESS | Hover sweep, click details, pin and sizes in fead43e. Added scheduled and manual Claude /usage, verified live cache update. Full-cycle timing, AccessKit, keyboard, DPI and glass remain pending. [Interim](reviews/2026-12-12-I-004-spike-interim.md) |
| I-004m | Premium motion and interaction refinement | Claude | I-004; owner approval 2026-12-12 | REVIEW | feat/I-004m-motion head 9e81e88; 61 tests, clippy clean, Windows interaction test passes; [results](reviews/2026-12-12-I-004m-results.md); owner hands-on review OK 2026-12-12; merged to dev and main, tag v0.1.0-preview; 60 Hz and 150/200% DPI checks open |
| I-004e | Ring elapsed-time markers: three styles, synchronized sweep | Claude | I-004m; owner approval 2026-12-13 | DONE | Owner review OK 2026-12-13; merged to dev and main, released in v0.3.0; [results](reviews/2026-12-13-I-004e-results.md); A12b; DPI/60 Hz checks open with the rest of V1.0 |
| I-016 | Gemini provider (Antigravity), steps G1–G5 | Claude | P-008 | IN REVIEW (owner everyday use) | G1–G5 done on `feat/I-016-gemini-provider` (rebased onto the P-008 docs branch). Local Release build ready. [Results](reviews/2026-12-17-I-016-results.md), A23 added. Not merged, pushed or released. |
| REL-0.4.0 | Package v0.4.0 and organize exe files | Claude | I-016 | IN REVIEW | Packaged locally 2026-12-27 on `chore/release-0.4.0`; publication needs I-016 review, sanitized history and owner approval |
| I-016 follow-up | Silent Windows polling | Codex | I-016 | REVIEW | [Tests and limitations](reviews/2026-12-21-I-016-silent-polling.md). Preserve all usage reads and foreground focus, prevent nested console launches. |
| I-004r | Claude refresh resilience (back-off, cooldown, circuit breaker) | Claude | I-004m | TODO | Before V1.0; A18–A19 |
| I-005 | Domain | Claude | I-004 passed | BLOCKED | A02–A06 |
| I-005a | Reusable resilience components | Claude | I-005 | BLOCKED | A18–A19 |
| I-006 | Coordinator | Claude | I-005, I-005a | BLOCKED | A06–A07 |
| I-007 | Storage | Claude | I-005 | BLOCKED | A06, A13–A14 |
| I-008 | Codex integration | Claude | I-006, I-007 | BLOCKED | A02, A05–A07, A14 |
| I-009 | Claude integration (cache watcher + status line) | Claude | I-006, I-007 | BLOCKED | A03, A06–A07, A14, A21 |
| I-010 | Windows lifecycle | Claude | I-006, I-007 | BLOCKED | A01, A13 |
| I-011 | Accessible widget and motion | Claude | I-010 | BLOCKED | A04, A08–A09, A12, A12a, A17 |
| I-012 | Fullscreen and power | Claude | I-010, I-011 | BLOCKED | A05, A07, A10 |
| I-013 | Alerts | Claude | I-007, I-012 | BLOCKED | A05–A06, A10–A11 |
| I-014 | End-to-end validation | Claude/Astra | I-008, I-009, I-013 | BLOCKED | A01–A15 including A12a |
| I-015 | Package and release review | Claude/Astra/owner | I-014, P07 distribution choice | BLOCKED | A16 and release approval |

Milestones: M1 covers I-005–I-011 core paths and quota alerts. M2 covers glass, full motion, pace and expected-reset alerts, and Low Resource modes. M3 covers I-014–I-015. The per-milestone resource check applies to every merge to dev.

Use TODO / IN_PROGRESS / BLOCKED / REVIEW / DONE. No implementation task starts from a proposal alone.
