# Task ledger

| ID | Task | Owner | Depends on | Status | Acceptance |
|---|---|---|---|---|---|
| P-001 | Inspect workspace and initialize local Git | Astra | — | DONE | Verified baseline b2fa913, no remote |
| P-002 | Provider feasibility research | Astra | P-001 | DONE | [Documented capabilities](../PROVIDER_CAPABILITIES.md), live qualification pending |
| P-003 | Q15 owner discussion | Astra | P-001 | DONE | Owner approved pin and secondary menu, see DECISIONS.md |
| P-004 | Architecture, UI, performance and implementation plan | Astra | P-002, P-003 | IN_PROGRESS | Required planning documents and measurable acceptance criteria |
| P-005 | Owner plan review | Owner | P-004 | TODO | Explicit approval before implementation |
| I-001 | Implementation task breakdown | Astra/Claude | P-005 | BLOCKED | Replace placeholder with approved, testable tasks |

Use TODO / IN_PROGRESS / BLOCKED / REVIEW / DONE; record test evidence and links as tasks progress. P-002 and P-003 may proceed independently.
