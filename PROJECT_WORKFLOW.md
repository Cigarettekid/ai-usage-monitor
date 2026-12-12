# Shared project knowledge and handover protocol

Owner requires reliable file organization and cross-agent continuity across fresh chats or context resets. The repository is the shared source of truth, not chat history or provider-specific memory.

## Organization
Keep AGENTS.md and CLAUDE.md at the root. Existing requirements documents remain at their original root paths in this bootstrap package to avoid broken references. Astra may migrate them into docs/ as a single documented change, updating every link, entry point and prompt. Maintain one canonical copy of each document. Keep docs/INDEX.md current. Put durable architecture decisions in DECISIONS.md (or linked ADRs); do not silently change owner approvals. Keep source and tests separate from planning records, generated artifacts, logs and runtime data. Do not invent stack-specific directories until architecture is approved.

## Session start
1. Read the applicable agent entry point, this workflow and Git rules.
2. Read STATUS, HANDOVER and TASKS in project/. Inspect current Git branch, status, recent history and relevant diff. If a record conflicts with actual repository state, report and reconcile it; never discard user work.
3. Load relevant requirements, decisions, plan and source files only; identify active task, acceptance criteria and blockers. If task is ambiguous or requires owner approval, ask before implementation.
4. Give a short recovery summary: current phase, active task, branch, outstanding decisions, proposed next step. Do not ask owner to repeat recorded answers.

## Checkpoints
Update status/tasks and the rolling HANDOVER.md at task boundaries, significant decisions, before ending a session, switching agents or likely context limits. Archive significant handovers under project/handoffs/YYYY-MM-DD-task-id.md (use unique suffix if needed). Keep rolling handover compact; link detailed evidence rather than paste conversations or huge logs. Record tests actually run and results, not assumptions. For interrupted sessions, save recoverable state and indicate whether the working tree is dirty. Do not commit unfinished work to main or hide failing tests. If recording a commit ID in a handover committed later, label it as the last code/checkpoint commit, not the hash of the commit containing the handover itself.

## Required handover fields
Date/agent; phase; active task ID; branch and last verified commit; completed work; in-progress work; changed files and rationale; decisions and links; exact test commands/results or not run; known issues/blockers; uncommitted/untracked changes; next concrete steps; references; owner approvals still needed. No credentials, access tokens, raw prompts, personal account usage, or unnecessary machine-specific paths.

## Maintenance
STATUS is a short current snapshot; TASKS is the task ledger with IDs, dependencies, acceptance criteria and status; HANDOVER is the latest resume point; DECISIONS records durable choices; OPEN_QUESTIONS tracks unresolved decisions. Update only files affected by a change. Historical records are evidence, not current instructions. Review records should identify findings, severity, fixes and verification. Prefer concise English documentation shared by both agents.
