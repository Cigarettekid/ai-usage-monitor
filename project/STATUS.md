# Current status

2026-12-12 · **P-007 per-provider refresh proposal and onWatch review drafted, awaiting owner decisions.** Branch docs/p-007-provider-refresh (stacked on docs/p-006-plan-revision). Local main and dev remain at baseline b2fa913. No remote, merge or production implementation.

- P-006 (plan revision) and I-000 (evidence) in REVIEW. P-007 adds:
  - per-provider schedulers, state and settings;
  - the Claude usage endpoint designed but **gated off** (no authorization mechanism exists);
  - event-driven Claude cache and status-line sources;
  - Claude interval options and a 429 breaker design;
  - a Codex event-first strategy with its own backoff.
- [onWatch review](reviews/2026-12-12-onwatch-review.md): do not adopt its architecture or code. Its Claude and Codex paths rotate and write back provider OAuth tokens to escape 429s and impersonate official clients. Several storage and state patterns are worth reimplementing clean-room.
- Open owner decisions: Q7 (Claude cache), Q9 (endpoint), Q10 (approve P-007), Q11 (contact Anthropic). Then revision-specific P-005 approval. I-001 onward blocked.
- Resume from [handover](HANDOVER.md).
