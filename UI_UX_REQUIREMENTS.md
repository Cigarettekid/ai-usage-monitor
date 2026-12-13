# Floating widget UX — v0.5

## Confirmed requirements
- Owner refinement, 2026-12-12. Make the entire UI feel simple, polished and fluid, with Apple-inspired visual restraint. Opening and dismissing windows and popups should feel particularly smooth. Preserve responsive input and the existing resource goals. See [proposed motion and styling](UI_DESIGN.md).
- Small draggable vertical stack of provider ring groups at top-right by default; left-click opens details. Hover only animates the selected rings.
- Reference: assets/claude_usage_reference.png. Preserve the visual principle, not necessarily exact styling.
- Each provider shows detected plan and all relevant quota windows. Each bar uses fill for percent consumed and a thin marker for percent of cycle elapsed. Display reset date/time and elapsed duration (e.g. Now: 12 min of 5 hr, Now: day 5 of 7). Percent remaining may be secondary, clearly labeled.

- 2026-12-13 (owner-approved): both circular rings also show the elapsed-cycle marker in a selectable style (Radial tick default, Small dot, Cutout; on/off), animated in step with the quota arcs. See [decisions](DECISIONS.md).

## Suggested design defaults (owner review)
- Always on top of normal windows, non-focus-stealing, 32–48 logical pixel icon, compact dark popup; planner may propose alternatives.
- One group per connected provider: outer five-hour ring, inner weekly ring, provider icon centered. Never average quotas. Distinguish unknown/stale states. Adapt or omit rings for other quota semantics; show all supported windows in popup.
- Persist position; constrain to visible work area; support multiple monitors and DPI scaling. Reposition popup at edges. Hover transfers into popup without dismissal; short close delay avoids flicker; suppress popup during drag.
- Background monitoring continues with popup closed. Dashboard and detailed analytics UI are deferred beyond V1.0. Notifications for quota, pace and reset confirmed. Tray is a proposed minimal lifecycle control.

## Quota semantics
- consumed_pct = provider-reported percentage used, or 100 minus provider-reported percentage remaining when semantics are verified.
- elapsed_pct = 100 * (now - cycle_start)/(cycle_end - cycle_start), clamped to 0–100, only when start/end and window semantics are reliable. A verified fixed-duration window may derive start from reset minus duration. Never invent a start date for rolling/dynamic windows; omit marker if unknown.
- Compare consumed and elapsed percentages as a linear pacing reference, not a forecast or guarantee. Keep marker and fill independent.
- Render provider-defined windows dynamically (session, weekly, model-specific, credits, etc.). No fixed two-bar schema. For non-time-based limits, use appropriate labels and omit time marker.
- Auto-detect plan using authorized reliable metadata; if unavailable show Unknown plan, offer optional manual selection, and distinguish manual vs detected. Do not infer subscription tier from usage percentages. Handle plan changes, account changes and stale observations.
- Show last successful update and stale/error/unsupported states; never present unknown as zero. Use timezone-aware reset timestamps and handle sleep/resume and reset transitions.

## Acceptance examples
- 19% consumed, 71% elapsed: fill ends before marker; 80% consumed, 30% elapsed: fill exceeds marker.
- Click icon, move into popup, move away: popup stays open during transition then dismisses. Drag and restart: proposed position persistence works. Near edges popup remains visible.
- Different plan with additional model-specific limit renders additional row without UI changes. Unknown plan or cycle start remains honestly labeled; no fabricated marker.

## Phased interface
- Floating widget: immediate quota, elapsed-cycle marker, reset countdown and freshness; keep compact.
- Later dashboard: all available selected metrics, including token/cache breakdown, costs, model/project breakdown, history and forecasts; label scope and provenance.
- Proposed V1.0 system tray: settings, show/hide, refresh, quit; later dashboard entry.

## Round 2 interaction requirements
- Only connected providers appear. Adding/removing a provider adds/removes its own ring group; stack vertically. Left-click opens the selected provider’s details with a Pin/Unpin button.
- Three selectable themes: Light, Dark, Transparent/Frosted Glass. Avoid continuous screen capture/blur; gracefully fall back to inexpensive composition if needed.
- Configurable icon appearance; alternative layouts are optional and should not delay the primary dual-ring design. Size and spacing are adjustable; drag the whole stack. Dimensions and opacity defaults remain proposals.
- Render consumed quota clockwise from top as proposed default; clearly label consumed vs remaining in popup.
- Notifications for quota thresholds, pace and reset; deduplicate and avoid repeated alerts on stale data.

## Round 3 — owner decisions
- Q13: Drag the entire vertical stack as one group; preserve relative positions.
- Q14: Automatically hide widget and suppress notifications during fullscreen games; continue monitoring. Restore visibility after exit, respecting prior manual visibility.
- Q15 was resolved after Round 3. See [owner decisions](DECISIONS.md) for the approved click and keyboard mapping.
- Q16: User-adjustable icon size and spacing.
- Q17: User-configurable quota notification thresholds with sensible defaults.
- Q18: Both automatic and manual Low Resource Mode controls.
