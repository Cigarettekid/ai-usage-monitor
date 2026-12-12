# Open Questions — v0.5

Owner questionnaire Q1–Q14 and Q16–Q18 are resolved. Q15 is deferred, not approved. Do not re-ask confirmed decisions. Research questions use P-prefixed IDs to avoid collisions.

| ID | Remaining question | Status |
|---|---|---|
| Q15 | Provider icon left-click and right-click interaction | Owner discussion with Astra required |
| P01 | Exact subscription tiers for test coverage and manual fallback | Planner research / owner if needed |
| P02 | Authorized provider interfaces and account-wide availability | Planner research |
| P03 | Fullscreen detection, notification suppression/recovery, low-resource triggers and overrides | Planner proposal |
| P04 | Default thresholds, pace tolerance and reset notification cooldown | Planner proposal |
| P05 | V1.0 historical collection scope, storage growth and export | Planner proposal |
| P06 | Framework, resource budgets, polling/backoff and measurement | Planner proposal |
| P07 | Distribution, licensing and installer/update strategy | Open |
| P08 | Alternative icon styles in V1.0 or later; opacity and size defaults | Planner proposal |

## Q15 — dedicated discussion brief
Compare left-click to pin/unpin the hover popup, open provider settings, request manual refresh, or do nothing (hover only). Consider right-click context menu as an optional way to expose secondary actions, not an approved final mapping. Also consider combining actions without clutter. Evaluate discoverability, accidental clicks during drag, keyboard accessibility, popup focus/dismissal, refresh rate limits, and interaction during fullscreen/low-resource mode. Provide concrete interaction sequences and a recommended mapping with tradeoffs. Ask owner to approve before finalizing; do not treat pin/unpin as confirmed or implement an irreversible choice. Hover behavior remains confirmed.

## Workflow questions (not blockers for local bootstrap)
- P09: Confirm proposed branch/review model (main/dev/task branches or simpler alternative).
- P10: Remote repository desired? Hosting, owner/name, visibility and permissions require approval before creation/push. Local Git is confirmed.
- P11: Final documentation organization and stack-specific ignore/CI settings, to be proposed by Astra.
