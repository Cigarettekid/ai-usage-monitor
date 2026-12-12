# Agent Instructions

## Requirements agent
Maintain product requirements, open questions, decisions and acceptance criteria. Separate owner-approved requirements from recommendations.

## Planning agent — Astra 6.3
Verify provider integration feasibility before choosing a stack. Produce ARCHITECTURE.md, IMPLEMENTATION_PLAN.md, provider capability matrix, acceptance criteria, dependency and security analysis, and unresolved questions. Identify assumptions explicitly. Do not start product implementation until owner approves the plan.

## Coding agent — Claude Opus
Implement approved tasks in small testable increments. Do not silently expand scope. Use modular provider interfaces, mocked provider fixtures, tests for missing/stale data, reset boundaries and deduplication. Never log secrets or unnecessarily retain prompts. Do not make paid model requests as part of routine polling. Report tests actually run, limitations, and remaining work. Keep docs current.

## Release boundary
Round 2 decisions supersede earlier hybrid MVP scope. V1.0 is a standalone widget; no web dashboard. Read DECISIONS.md and PERFORMANCE_REQUIREMENTS.md. Validate total resource overhead and avoid unsupported quota claims.

Round 3: Q15 is deferred for Astra to discuss with the owner; no final click mapping is approved. Claude must not silently choose one. See DECISIONS.md and OPEN_QUESTIONS.md.

## Shared repository and session protocol (mandatory for both agents)
- Codex/Astra owns planning and repository bootstrap; Claude owns approved implementation. Both maintain the same version-controlled records. Read `PROJECT_WORKFLOW.md` and `GIT_WORKFLOW.md` for detailed rules.
- At session start read `project/STATUS.md`, `project/HANDOVER.md`, `project/TASKS.md`; inspect `git status --short --branch`, current branch, and recent commits if a repository exists. Reconcile discrepancies with actual files and tests before resuming. Read `docs/INDEX.md` to locate task-specific documents; do not indiscriminately load the entire repository.
- Update task status, decisions and handover at meaningful checkpoints, before switching agents/chats, before anticipated context compaction, and before ending a session. Never rely on being able to detect the remaining context window. Preserve uncommitted owner edits and clearly document dirty state.
- Use a local Git repo; bootstrap it safely before planning edits. Remote creation/push requires owner-approved destination and visibility. Work on task branches, use small reviewable commits, keep secrets and runtime telemetry out of Git, and never force push or destructively reset user changes. Follow GIT_WORKFLOW.md.
- Treat Q15 as unresolved; no production implementation before plan approval. The owner-approved scope is V1.0 widget only.
