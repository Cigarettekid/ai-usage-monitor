# Task ledger

Status is tracked here. See [scope by task](../IMPLEMENTATION_PLAN.md) and [acceptance cases](../ACCEPTANCE_CRITERIA.md). DONE for research means documentation evidence only.

| ID | Task | Owner | Depends on | Status | Acceptance |
|---|---|---|---|---|---|
| P-001 | Local bootstrap | Astra | — | DONE | b2fa913, no remote |
| P-002 | Provider research | Astra | P-001 | DONE | [Capability matrix](../PROVIDER_CAPABILITIES.md), live checks pending |
| P-003 | Q15 discussion | Astra/owner | P-001 | DONE | [Owner resolutions](../DECISIONS.md) in ccd5627 |
| P-004 | Design, smooth motion and roadmap | Astra | P-002, P-003 | REVIEW | [Plan package](../docs/INDEX.md) and acceptance coverage |
| P-004a | [Independent pre-implementation review](../docs/CLAUDE_REVIEW.md) | Claude | P-004 draft | REVIEW | [Findings](reviews/2026-12-12-P-004a-claude-review.md) delivered; awaiting owner discussion |
| P-005 | Owner plan review | Owner | P-004, P-004a | BLOCKED | Discuss findings, then obtain explicit revision-specific approval |
| I-001 | Synthetic qualification setup | Claude | P-005, reviewed dev | BLOCKED | A02–A07, A14 fixtures |
| I-002 | Codex qualification | Claude | I-001 | BLOCKED | F1–F4 Codex |
| I-003 | Claude qualification | Claude | I-001 | BLOCKED | F1–F4 Claude |
| I-004 | Native viability and review | Claude/Astra | I-002, I-003 | BLOCKED | F5 and recorded feasibility outcome |
| I-005 | Domain | Claude | I-004 passed | BLOCKED | A02–A06 |
| I-006 | Coordinator | Claude | I-005 | BLOCKED | A06–A07 |
| I-007 | Storage | Claude | I-005 | BLOCKED | A06, A13–A14 |
| I-008 | Codex integration | Claude | I-006, I-007 | BLOCKED | A02, A05–A07, A14 |
| I-009 | Claude integration | Claude | I-006, I-007 | BLOCKED | A03, A06–A07, A14 |
| I-010 | Windows lifecycle | Claude | I-006, I-007 | BLOCKED | A01, A13 |
| I-011 | Accessible widget and motion | Claude | I-010 | BLOCKED | A04, A08–A09, A12, A12a |
| I-012 | Fullscreen and power | Claude | I-010, I-011 | BLOCKED | A05, A07, A10 |
| I-013 | Alerts | Claude | I-007, I-012 | BLOCKED | A05–A06, A10–A11 |
| I-014 | End-to-end validation | Claude/Astra | I-008, I-009, I-013 | BLOCKED | A01–A15 including A12a |
| I-015 | Package and release review | Claude/Astra/owner | I-014, P07 distribution choice | BLOCKED | A16 and release approval |

Use TODO / IN_PROGRESS / BLOCKED / REVIEW / DONE. No implementation task starts from a proposal alone.
