# Owner decisions

## 2026-12-12 · Claude review before implementation

The owner requests Claude Opus's independent validation and engineering opinion before implementation. Complete P-004a and present the findings for discussion before P-005. This request grants no plan approval, merge authorization or permission to start I-001.

## 2026-12-12 · visual and motion refinement

The owner wants a polished, Apple-inspired minimalist visual style across V1.0 and fluid transitions throughout, especially when opening windows and popups. This supersedes the earlier design proposal to disable all animation. Retain the resource, accessibility and fullscreen constraints. Exact styling, timings and performance thresholds in [UI design](UI_DESIGN.md) remain proposals. Plan approval is still pending.

## 2026-12-12 · owner responses after Round 3

These decisions supersede earlier deferrals, including the original planning prompt.

- **Q15 resolved.** Hover shows details. Left-click pins or unpins them. Drag cancels activation. Enter mirrors left-click, Escape dismisses. Right-click or Shift+F10 opens a secondary menu with refresh and settings. Fullscreen hides details and Low Resource Mode preserves refresh limits.
- **P02 resolved conditionally.** Accept passive Claude readings for V1.0, subject to verification. Monitoring continues when idle, age stays visible, and alerts and durable history are withheld when identity or freshness cannot be verified. No independent Claude background fetch is assumed.
- **P09 resolved.** Keep main stable. Review short-lived task branches into dev and review releases from dev into main. Owner approval is required for merges. No remote or push authorized.
- These choices do not approve a technology stack, proposed defaults, benchmarks, implementation plan, merge or release.

## Earlier rounds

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
- Q15 was deferred in Round 3 and resolved in the 2026-12-12 owner responses above.
- Q16: User-adjustable icon size and spacing.
- Q17: User-configurable quota notification thresholds with sensible defaults.
- Q18: Both automatic and manual Low Resource Mode controls.

## Final workflow requirements (v0.6)
- Owner requires maintainable file organization, persistent progress/decision records and cross-agent handover to recover quickly in fresh chats.
- Codex/Astra must initialize a local Git repository safely; both agents must follow disciplined Git practices.
- Provide AGENTS.md and CLAUDE.md as shared/agent-specific instruction entry points. Shared workflow is version-controlled.
- Branch model subsequently approved above. Private remote (if desired), exact directory migration and review tooling remain recommendations; remote setup requires owner approval.
