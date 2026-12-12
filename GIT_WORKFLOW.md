# Git workflow — shared by Codex and Claude

## Bootstrap (Codex/Astra)
Inspect the project directory and `git status` / `git rev-parse --show-toplevel` first. Do not initialize inside an unrelated parent repository or overwrite existing Git history. If no repository exists, initialize a local Git repository with main (`git init -b main`, or compatible equivalent). Verify Git identity; ask owner if missing rather than inventing it. Review .gitignore, inspect staged diff and check for secrets before staging the initial project documentation. Create a baseline documentation commit. Report repo path, branch, commit and status. Do not create a remote or push until owner approves hosting, name and visibility; recommend private if a remote is desired. Never overwrite an existing remote.

## Branching proposal (Astra to confirm with owner)
Use main for stable reviewed releases, dev for integration, and short-lived `feat/<task-id>-<slug>`, `fix/<task-id>-<slug>`, `docs/<task-id>-<slug>` branches from dev. Bootstrap main/dev as needed after confirming the policy. For a tiny solo project Astra may propose a simpler main + task-branch model; document approval before changing the policy. Prefer PRs into dev and reviewed release PRs into main. For local-only Git use equivalent documented review and owner-approved merges. Remote branch protection and CI are configured only when available/authorized; do not claim they exist merely because policy requires them.

## Daily practices
- Check branch, status and relevant diffs before editing. Never overwrite unrelated changes. Use separate worktrees/branches for concurrent agents if needed; avoid concurrent edits to the same working tree.
- Each task has an ID, clear scope, acceptance criteria and tests. Keep commits atomic and understandable. Use conventional-style messages such as `feat(widget): add quota rings` or `docs(plan): record provider feasibility`.
- Stage intended files explicitly; inspect staged diff. Run applicable format/lint/build/test checks and document actual results. Do not mark tests passed if not run. WIP checkpoint commits are allowed on task branches, clearly labeled, never treated as release-ready.
- PR/review includes task ID, summary, design/API changes, test evidence, resource impact when relevant, limitations and rollback notes. Require review and owner approval before release merge; Codex may review Claude's implementation. Fix findings and re-test. No self-approved release.
- No force pushes, destructive resets, history rewrites, deletion of user branches, or silent conflict resolution that drops changes. Ask before destructive operations. Do not commit secrets, credential stores, local provider logs, usage databases, build output, or personal data.
- Update CHANGELOG for releases, tag approved releases (e.g. v1.0.0), maintain handover and task records in the relevant branch. No release until acceptance criteria pass or owner explicitly accepts documented exceptions.
