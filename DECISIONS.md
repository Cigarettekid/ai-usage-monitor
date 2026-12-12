# Owner decisions — Rounds 1–3

Round 2 supersedes Round 1 release scope where inconsistent.
- Long-term hybrid application; V1.0 widget only, web dashboard later.
- Windows, subscription-based Codex and Claude Code, account-wide target, adaptive refresh, auto-start.
- All eight original metric categories retained on roadmap; availability not guaranteed.
- Automatic plan detection, dynamic quota windows, Claude-style elapsed marker and reset labels.
- One dual-ring group per connected provider, outer 5h and inner weekly consumption where applicable, centered provider icon, vertically stacked at top-right, draggable, lower-left provider popup. Configurable appearance.
- Selectable light, dark, frosted-glass themes.
- Notifications: quota, pace, reset.
- Indefinite history with manual deletion; single account per provider; local-only storage.
- Very low resource consumption prioritized for gaming and training.
- Gemini and DeepSeek future providers.
- Astra 6.3 plans; Claude Opus implements after approval.
- Proposed numeric performance targets, tray, exact icon dimensions, polling cadence and alternative styles are not owner-approved.

## Round 3 — owner decisions
- Q13: Drag the entire vertical stack as one group; preserve relative positions.
- Q14: Automatically hide widget and suppress notifications during fullscreen games; continue monitoring. Restore visibility after exit, respecting prior manual visibility.
- Q15: DEFERRED. Pin/unpin was selected provisionally but is NOT approved. Astra must discuss left-click alternatives with owner before finalizing.
- Q16: User-adjustable icon size and spacing.
- Q17: User-configurable quota notification thresholds with sensible defaults.
- Q18: Both automatic and manual Low Resource Mode controls.

## Final workflow requirements (v0.6)
- Owner requires maintainable file organization, persistent progress/decision records and cross-agent handover to recover quickly in fresh chats.
- Codex/Astra must initialize a local Git repository safely; both agents must follow disciplined Git practices.
- Provide AGENTS.md and CLAUDE.md as shared/agent-specific instruction entry points. Shared workflow is version-controlled.
- Proposed main/dev/task branches, private remote (if desired), exact directory migration and review tooling remain recommendations; remote setup requires owner approval.
