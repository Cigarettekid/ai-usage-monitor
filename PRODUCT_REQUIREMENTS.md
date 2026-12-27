# AI Usage Monitor — Product Requirements
Version 0.5 | Rounds 1–3 confirmed | Planning handoff

## Owner update · 2026-12-13

Support Claude Desktop and standalone Claude Code on Windows alongside VS Code. For a single subscription, provide one Claude ring with the same available windows, reset information, reading age, manual refresh and scheduled refresh across clients. Qualify each setup independently before claiming support. See [A22](ACCEPTANCE_CRITERIA.md).

## Confirmed scope — Round 1
- Windows desktop widget first. V1.0 excludes the web dashboard; hybrid widget + local web dashboard is the long-term vision. Minimal settings and lifecycle controls are allowed; tray implementation is a planner proposal.
- Continuously monitor Codex and Claude Code subscription usage, targeting account-wide scope wherever authorized and supported.
- Automatically detect subscription plans and adapt to provider-defined quota semantics.
- Required metrics (where available): remaining quota percentage, reset countdown, input/output/cache tokens, actual and estimated costs, usage by model, usage by project, historical usage charts, predicted quota exhaustion.
- Adaptive refresh; automatically start with Windows and continue monitoring when VS Code is closed or popup hidden.
- Future extensibility for Gemini and DeepSeek.
- Planning agent: Astra 6.3 (owner-designated); implementation agent: Claude Opus.

## Data integrity and proposed safeguards
- Distinguish account-wide quota from local token/project telemetry; never present local totals as account-wide or sum overlapping observations. Show scope per metric.
- Distinguish actual billed charges, subscription fees and hypothetical API-equivalent estimates; unavailable costs are not zero. Do not imply subscription tokens incur API charges.
- Forecasts require sufficient observations and known quota semantics; identify uncertainty and omit unreliable forecasts.
- Adaptive polling must respect provider limits, use backoff on errors, reduce idle activity and refresh after resume; exact cadence to be designed by planner.
- Show last successful refresh, stale/error/unsupported states, and provenance.
- Confirmed local-only storage, indefinite history retention with manual deletion, one account per provider; read-only collection, no unnecessary prompt/source-code retention or credential exposure. No paid model inference for routine monitoring.
- All selected features remain long-term product scope; defer detailed analytics UI to later releases; planner should propose phased delivery and identify unsupported metrics rather than promise unavailable data.

## Technical discovery gate
Planner must verify supported provider interfaces, authentication, quota semantics, operating-system support, rate limits, and whether account-wide data is obtainable without unsupported endpoints. Prefer official interfaces and existing authorized local telemetry. Do not assume the existence of a public quota API. Windows is confirmed; investigate Windows-native clients and WSL only if needed. Document gaps and alternatives before implementation.

## References
- https://help.openai.com/en/articles/11369540-using-codex-with-your-chatgpt-plan
- https://chatgpt.com/codex/pricing/
- https://support.claude.com/en/articles/14552983-models-usage-and-limits-in-claude-code

## Owner-confirmed interaction and quota requirements
- Small usage-representing icon defaults to top-right of screen; draggable.
- Hover sweeps the remaining-quota arcs. Left-click opens details with a Pin/Unpin button.
- Claude-style progress bars show consumed quota and a distinct elapsed-cycle marker on the same scale; show reset time and elapsed time labels.
- Automatically detect the active user plan where reliable metadata is available and adapt usage windows and quota semantics to it. Do not assume all plans share 5-hour and weekly limits.
- See UI_UX_REQUIREMENTS.md for details and proposed defaults.

## Round 2 — confirmed scope and priorities
- Per connected provider: a dual concentric ring group, outer ring five-hour quota remaining, inner ring weekly quota remaining, provider icon in center. Stack groups vertically at top-right; only connected providers appear. Other quota semantics must be supported honestly. Appearance configurable; dual rings are the primary design.
- User-selectable Light, Dark and Transparent/Frosted Glass themes.
- Owner refinement, 2026-12-12. Apply a cohesive, Apple-inspired minimalist look and fluid motion across the widget, popups, notices and settings. Preserve low overhead at rest and during games and training.
- Notifications for quota thresholds, excessive consumption pace and quota reset. Thresholds user-configurable; defaults and cooldowns TBD.
- One account per provider; local-only data storage, retain history indefinitely with manual deletion.
- V1.0 widget only: provider connection/settings, floating ring groups, click-open details, adaptive background collection, auto-start, notifications, local persistence. No web dashboard or detailed analytics UI in V1.0. Collect verified history/metrics where low-cost and useful; planner to decide exact collection scope. Later dashboard includes selected token/cost/model/project/history/forecast features where available.
- Minimize total CPU, RAM, GPU, disk and network overhead, particularly during gaming and model training. Avoid continuous rendering, background browser processes where feasible and paid model calls. See PERFORMANCE_REQUIREMENTS.md.

## Round 3 — owner decisions
- Q13: Drag the entire vertical stack as one group; preserve relative positions.
- Q14: Automatically hide widget and suppress notifications during fullscreen games; continue monitoring. Restore visibility after exit, respecting prior manual visibility.
- Q15 was resolved after Round 3. See [owner decisions](DECISIONS.md) for the approved click and keyboard mapping.
- Q16: User-adjustable icon size and spacing.
- Q17: User-configurable quota notification thresholds with sensible defaults.
- Q18: Both automatic and manual Low Resource Mode controls.

## Development governance (owner requirement)
Maintain shared, version-controlled project knowledge for Codex and Claude, including status, tasks, decisions, handovers and documented test evidence. Codex must bootstrap local Git and both agents must follow the shared Git workflow. See PROJECT_WORKFLOW.md and GIT_WORKFLOW.md. This does not expand V1.0 product scope.
