# Latest handover

2026-12-12 · Claude Opus · P-007 proposal and onWatch review → owner decisions and Astra review. Branch docs/p-007-provider-refresh, created from docs/p-006-plan-revision at fd4b322. Earlier branches: docs/p-006-plan-revision (P-006, I-000, OAuth assessment) and docs/p-001-v1-planning (P-004, P-004a). Local dev and main at b2fa913. No remote. Check git status and log on resume.

- **Completed this step:** [onWatch source review](reviews/2026-12-12-onwatch-review.md) of v2.15.1 and commit 0ab1009 (read-only clone outside the repository, not built or run). P-007 proposal sections added to [architecture](../ARCHITECTURE.md), [provider matrix](../PROVIDER_CAPABILITIES.md), [UI settings](../UI_DESIGN.md), [security](../SECURITY.md) and [acceptance/test plan](../ACCEPTANCE_CRITERIA.md) (A18–A20). The owner request is recorded as a proposal in [decisions](../DECISIONS.md). Q10 and Q11 added to [open questions](../OPEN_QUESTIONS.md).
- **Key conclusions:**
  - No acceptable authorization exists for `api/oauth/usage`, so C1 stays gated off.
  - onWatch shows the endpoint is only usable through token rotation (its "~5 requests per token" note), which is forbidden.
  - The Claude interval options apply to C1 only. C2 (client cache, file-event) and C3 (status line) cost nothing between events.
  - Codex is event-first, but whether notifications cover other processes is unverified (I-002).
- **Earlier context:** P-006 revision and I-000 report are in REVIEW. The OAuth endpoint assessment leaves Q9 open. ~/.claude/settings.json was restored after I-000 (hash verified).
- **Tests:** documentation only. git diff --check run before commit.
- **Owner decisions needed:** Q7, Q9, Q10, Q11, then revision-specific P-005. Branch integration needs separate approval.
- **Astra next:** review the P-006 handoff, then the P-007 sections (breaker thresholds, budget of 12 per hour, C2 file-event design, Codex notification question).
- **Stop before implementation.** No authentication mechanism or I-001 work.
