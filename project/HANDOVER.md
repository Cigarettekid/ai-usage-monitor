# Latest handover

2026-12-12 · Claude Opus · P-006 draft and I-000 → Astra review and owner decisions. Branch docs/p-006-plan-revision, created from docs/p-001-v1-planning at a11d1c0. Last plan checkpoint 846ffcf. Local dev and main at b2fa913. No remote. Check git status and log on resume.

- **Completed:** owner responses Q1–Q6 recorded in [decisions](../DECISIONS.md). Targeted P-006 revisions drafted across provider, architecture, roadmap, benchmarks, acceptance, UI, security, open questions and ledger. Each section is marked "P-006 revision · Claude draft for Astra review". I-000 evidence check run and [reported](reviews/2026-12-12-I-000-evidence.md).
- **I-000 key results:**
  - Codex app-server read works from the VS Code–bundled codex.exe 0.177.3 (Plus, 300/10080-minute windows, about 0.8 s, peak working set 114 MB, commit 27 MB, no MCP or plugin processes).
  - The Claude status line was not invoked in the VS Code panel.
  - The official client's `cachedUsageUtilization` in ~/.claude.json carries observation time, account identity and fixed weekly cycle data. It is undocumented and slow to refresh.
  - `claude auth status` exposes undocumented subscriptionType and planTier.
- **State restored:** ~/.claude/settings.json restored byte-for-byte (hash verified). Probes and logs stay in a temporary scratch directory outside the repository and are not committed.
- **Tests:** documentation only. git diff --check run before each commit. Probe commands are described in the I-000 report.
- **OAuth endpoint:** the owner asked to reconsider `api/oauth/usage`. The [assessment](reviews/2026-12-12-oauth-usage-endpoint.md) recommends against it (no authorization path; token refresh and 429 risks to the official client; not independent when the client is closed). Architecture unchanged. Q9 is open.
- **Owner decisions needed:** Q9, Q7 (adopt the unofficial Claude client cache as the primary source), optional Q8 retest, then revision-specific P-005 approval after Astra reviews P-006. Merging into dev needs separate approval.
- **Astra next:** review the [P-006 handoff](handoffs/2026-12-12-P-006.md) and fold in the I-000 items (Claude cache path if Q7 is approved, Codex discovery and Authenticode check, explicit outbound allowlist, peak-gate definition). Record any disagreements for the owner.
- **Stop before implementation.** I-001 onward stays blocked.
