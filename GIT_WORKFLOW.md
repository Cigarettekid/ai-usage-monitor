# Git workflow — shared by Codex and Claude

## Bootstrap (Codex/Astra)
Inspect the project directory and `git status` / `git rev-parse --show-toplevel` first. Do not initialize inside an unrelated parent repository or overwrite existing Git history. If no repository exists, initialize a local Git repository with main (`git init -b main`, or compatible equivalent). Verify Git identity; ask owner if missing rather than inventing it. Review .gitignore, inspect staged diff and check for secrets before staging the initial project documentation. Create a baseline documentation commit. Report repo path, branch, commit and status. Do not create a remote or push until owner approves hosting, name and visibility; recommend private if a remote is desired. Never overwrite an existing remote.

## Branching proposal (Astra to confirm with owner)
Use main for stable reviewed releases, dev for integration, and short-lived `feat/<task-id>-<slug>`, `fix/<task-id>-<slug>`, `docs/<task-id>-<slug>` branches from dev. Bootstrap main/dev as needed after confirming the policy. For a tiny solo project Astra may propose a simpler main + task-branch model; document approval before changing the policy. Prefer PRs into dev and reviewed release PRs into main. For local-only Git use equivalent documented review and owner-approved merges. Remote branch protection and CI are configured only when available/authorized; do not claim they exist merely because policy requires them.

## Local review and release proposal

The baseline is on main. The planning branch starts there pending P09. If dev is approved, create it at the reviewed baseline before integrating planning. If direct review into main is approved, use the same checks on each task. Never infer merge approval from permission to write a plan.

1. Record task, base and head hashes. Inspect `git diff <base>...HEAD` and run `git diff --check <base>...HEAD`. Check links, ignore coverage and staged contents for sensitive data. Use the [review template](.github/pull_request_template.md) locally under project/reviews/ too.
2. Have an independent reviewer record findings by severity, fixes and retest evidence. Block on data leakage, misleading usage, release gate failures and unaddressed regressions. Obtain owner merge approval. Integrate the reviewed head only. Re-review changes after resolving conflicts.
3. Proposed Windows checks for each implementation change are formatting, warnings, clean locked Release build, unit tests, synthetic provider contracts, privacy checks and a UI smoke test. Keep credentials and online calls out of CI. Run manually until an approved runner exists. Qualify real integrations and performance on representative hardware separately.
4. For release, review the complete candidate, reproducible build instructions, dependency inventory, acceptance evidence, upgrade and rollback rehearsal. Verify signature and checksum, update changelog, get explicit owner approval and tag the reviewed main commit. Keep prior installer and compatible storage recovery instructions. Revert defects with a reviewed new commit.

## Daily practices
- Check branch, status and relevant diffs before editing. Never overwrite unrelated changes. Use separate worktrees/branches for concurrent agents if needed; avoid concurrent edits to the same working tree.
- Each task has an ID, clear scope, acceptance criteria and tests. Keep commits atomic and understandable. Use conventional-style messages such as `feat(widget): add quota rings` or `docs(plan): record provider feasibility`.
- Stage intended files explicitly; inspect staged diff. Run applicable format/lint/build/test checks and document actual results. Do not mark tests passed if not run. WIP checkpoint commits are allowed on task branches, clearly labeled, never treated as release-ready.
- PR/review includes task ID, summary, design/API changes, test evidence, resource impact when relevant, limitations and rollback notes. Require review and owner approval before release merge; Codex may review Claude's implementation. Fix findings and re-test. No self-approved release.
- No force pushes, destructive resets, history rewrites, deletion of user branches, or silent conflict resolution that drops changes. Ask before destructive operations. Do not commit secrets, credential stores, local provider logs, usage databases, build output, or personal data.
- Update CHANGELOG for releases, tag approved releases (e.g. v1.0.0), maintain handover and task records in the relevant branch. No release until acceptance criteria pass or owner explicitly accepts documented exceptions.
