# Windows widget design

P-004 · 2026-12-12 · The [owner decisions](DECISIONS.md) govern scope and input. Dimensions, timing, tray, menu details and visual treatments below are proposed defaults.

> **P-006 revision · Claude draft for Astra review · 2026-12-12.** Adds Claude trust-mode wording, plan-label precedence, a true hide in fullscreen and the glass caveat. See [owner responses](DECISIONS.md).

## Visual direction and motion

**Owner direction** · Apple-inspired simplicity and fluid motion across the app, especially when opening a window. Use original Windows-native styling. The following visual and timing values are candidates for testing.

### Visual system

- Start with a quiet silhouette. Keep the floating stack free of permanent labels, panels and shadows around each ring. In details, lead with the provider and the two percentages. Keep plan, scope, reset and freshness readable in a lower visual tier. Give stale or uncertain readings explicit text next to the affected value.
- Use a 4 DIP spacing grid, 16 DIP popup padding, 12 DIP between related rows and 20 DIP between sections. Try 16 DIP outer corners, a subtle one-pixel edge and one soft shadow. Separate rows with whitespace. Reserve dividers for distinct groups. Keep glass subtle so text stays crisp.
- Use the Windows system sans serif, semibold 16 DIP headings, 14 DIP values and 13 DIP supporting labels at default scale. Right-align percentages with tabular digits. Keep icon strokes, corner treatment, focus rings and spacing consistent in settings, setup, confirmations and notices. Reserve strong color for usage, selection and warnings. Keep all three themes recognizably related.

### Motion choreography

| Action | Proposed response |
|---|---|
| Reveal details after hover dwell | Lay out at final size and position before the first frame. Fade in while moving 6 DIP away from the icon toward the final anchor over 160 ms. Ease out with a quick start and gentle stop. Mirror direction when placement flips. Keep text at its final scale. |
| Leave or dismiss | After the normal hover grace period, fade out toward the icon over 110 ms. Escape bypasses the grace period. Re-entry reverses smoothly from the current position and opacity. |
| Switch provider or pin | Keep the shell stable when space permits. Replace the provider and its values together. Use a 100 ms reveal for incoming content and a subtle pin-state fade. Never blend two providers' numbers or reopen the entire popup to pin it. |
| Refresh a ring or bar | Ease the arc or fill to the new value over 180 ms only for comparable fresh readings within the same cycle. Update numeric text and accessibility values immediately. Snap on reset, stale data, uncertainty, identity change or correction. Never animate through invented values on startup. |
| Drag and release | Cancel transitions on capture for a drag. Follow the pointer directly. No trailing movement, inertia or spring overshoot. Clamp the group once at release. |
| Settings, menus and notices | Respect native window and menu transitions. Use one 140–180 ms entrance for custom panels and short fades for state feedback. Avoid double-animation, bouncing, pulsing and repeated attention effects. |

Use elapsed time and display-paced presentation during active transitions only. Input always takes precedence. Retarget interrupted transitions from their current visual state and drop obsolete frames. Keep hit testing aligned with the visible surface and preserve the hover corridor. Switching providers, closing or dragging must never wait for a transition to finish. Use cached view state so reveal does not wait for provider I/O.

Honor the Windows animation preference. When animations are disabled or Low Resource Mode is active, show final states immediately. On fullscreen entry, hide immediately and cancel all visual work. No animation timers or repeating renders when settled.

## What appears

Start at the top right of the primary monitor's work area with a 16 DIP inset. Each connected provider has one 44 DIP square hit target. Stack them vertically with 8 DIP gaps. A connection is an enabled, enrolled source, including a temporarily offline source. Never show disconnected placeholders. A proposed tray menu provides Show/Hide, Connect, Settings, Refresh eligible sources and Quit. With no connections, explain setup through settings. Closing details or hiding the widget leaves collection running.

- Center a licensed provider mark or an accessible identifying monogram pending rights clearance. Draw two 3 DIP strokes separated by 2 DIP. Outer = five-hour consumption. Inner = general weekly consumption. Fill clockwise from 12 o'clock. Scale geometry with size. Allow 36–72 DIP and 4–24 DIP spacing. Reflow as one unit.
- Preserve ring positions. For a known inapplicable limit omit its track. For missing data use a broken neutral track and question glyph. For stale data use a muted last-known arc with a clock badge and age. For unverified data use a distinct dotted outline and explicit popup label. True zero gets an intact empty track. No inferred rings for credits, model-specific or ambiguous pools.
- Use the verified general bucket for each ring. When multiple plausible buckets compete, label the ambiguity in details and leave that ring unknown. Show every supplied limit as a separate row with its scope and age. Use a bounded scroll region for extra rows.

### Hover detail sketch

Synthetic fixed-cycle example based on the [owner reference](assets/claude_usage_reference.png). The vertical tick is elapsed time, independent of the filled segment. The top-right mark below represents the selected icon. Labels remain readable without color.

    ┌───────────────────────────────────────────┐  ◎
    │ Codex · Plus (detected)        Account    │
    │ Verified 2 min ago                        │
    │                                           │
    │ Five hours             80% used · 20% left│
    │ ██████│█████████░░░░                      │
    │ 1 h 30 m elapsed · resets in 3 h 30 m     │
    │ Sat 12 Dec · 8:30 PM PST                  │
    │                                           │
    │ Weekly                 19% used · 81% left│
    │ ████░░░░░░░░░░│░░░░░                      │
    │ 5 d elapsed · resets in 2 d               │
    │ Mon 14 Dec · 5:00 PM PST                  │
    └───────────────────────────────────────────┘

Target width 320–380 DIP, shortened by available work area. Anchor below and left of the selected icon, clear of other rings. Flip horizontally or vertically, then clamp. Show detected/manual/unknown plan, source and scope, per-row exceptions, exact localized reset and rounded countdown, the last verified success or “Received 8 min ago · age unverified”. For Claude in Trusted mode show “As of last Claude Code activity · 12 min ago” and, once per connection or in details, “Account assumed from your connection. Usage in claude.ai or Desktop appears after your next Claude Code response.” Strict mode adds “Display only”. Plan label shows Detected, Unofficial, Manual or Unknown Plan, in that precedence. Show “Expected reset” until a fresh reading confirms the new cycle. Use “Waiting for Claude Code activity”, “Sign in using the provider”, “Reset pending confirmation” or “Limit unavailable” as applicable. Do not show a marker or implied elapsed duration without a trustworthy cycle. An empty provider state is never 0%.

### Q15 · owner resolved on 2026-12-12

| Left-click option discussed | Benefit | Tradeoff |
|---|---|---|
| **Pin/unpin, selected** | Hold details while moving away to compare work. No network request. | Needs visible pinned state and an obvious dismissal path. |
| Settings | Fast setup access | Frequent inspection opens a focus-taking window. |
| Refresh | Direct action for pull sources | Accidental requests, rate limits and no independent Claude read. |
| Hover only | Least accidental activation | No persistent view and weaker discoverability. |

The owner also selected a secondary menu. Expose a short “Click to pin · Right-click for options” hint on initial hover and accessible descriptions. Avoid double-click variants.

1. **Inspect** — hover for 200 ms to show details without activation. Keep open across the pointer corridor into the popup and while over either surface. Dismiss 300 ms after leaving both if unpinned. Update visible minute labels on minute boundaries, with a single wake at expiry.
2. **Pin** — left button release on the same icon without drag pins the popup, showing a pin glyph. Repeat to unpin and return to hover behavior. Propose one pin at a time. Hover another provider for temporary inspection and restore the pin on exit. Explicitly pinning another replaces it. Escape dismisses and clears the pin, with hover rearmed after pointer exit. Outside clicks leave a pin in place.
3. **Move** — capture pointer on press. Crossing the Windows drag rectangle cancels clicks and hides details. Drag the entire stack, preserving order and gaps. Capture loss cancels activation. On completion clamp to the monitor work area, persist monitor-relative logical coordinates and restore an eligible pin. On monitor removal choose the nearest visible area. Recompute on DPI changes.
4. **Options** — right-click or Shift+F10 opens a native menu for that provider. Offer Refresh and Settings. Show the next eligible time if throttled. For passive mode label the action “Check connection” and explain the provider’s /usage view. No automatic retry from opening a menu.
5. **Keyboard** — tray “Focus providers” explicitly activates navigation. Arrows select, Enter mirrors left-click, Shift+F10 opens options, Escape closes the active menu first then details. Handle keys only within owned focus, never a system-wide hook. Expose name, status, percentages, scope, reset, age, pinned state and invoke actions via UI Automation. Settings support Tab, screen readers, size/spacing controls and reset position.

## Visibility, gaming and training

Keep separate manual visibility, fullscreen suppression and resource mode flags. Effective visibility requires manual show, at least one connection and no suppression. A hidden stack cannot open details. Preserve manual visibility across fullscreen. Dismiss transient surfaces and pins on entry. Do not reopen popups or deliver missed notices on exit.

- Observe foreground, minimize and relevant bounds changes with out-of-context [WinEvents](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwineventhook). Debounce repeats, sample on entry/resume/display changes and before notices. Combine [shell notification state](https://learn.microsoft.com/en-us/windows/win32/api/shellapi/ne-shellapi-query_user_notification_state) with visible foreground frame covering its monitor within 2 physical pixels. Exclude shell desktop, own windows and minimized windows. Compare monitor bounds, not merely work area. Treat borderless coverage conservatively even for non-games. Test taskbar auto-hide, multi-monitor and exclusive modes. No injected code, capture or game-process scans.
- Suppression is a true hide (`SW_HIDE`), never zero opacity, because a visible topmost layer over a borderless game can force extra composition. Immediately suppress on a fullscreen candidate on any foreground monitor. Recheck after 500 ms and restore after 3 s continuously clear. Use a 5 s fallback check for missed foreground transitions, coalesced with other wakes. Also suppress notices on lock, presentation, shell refusal or unknown notification state. Monitoring and freshness accounting continue. Do not activate a window over a game.
- Propose Auto / Force Low / Normal. Auto enters reduced mode on fullscreen or an OS [power-saving signal](https://learn.microsoft.com/en-us/windows/win32/power/power-setting-guids), exits after 60 s clear. Force Low persists through recovery. Normal overrides power saving only. Fullscreen always enforces reduced work and suppression. For training without a reliable OS signal use Force Low. Do not run a continuous GPU/process detector.
- Reduced mode uses the [slower scheduler](ARCHITECTURE.md), solid backgrounds, immediate state changes, coalesced writes and zero hidden paints.

## Appearance and accessibility

| Theme | Surface / text | Quota fill / elapsed tick |
|---|---|---|
| Light | #FFFFFF / #172033 | #075CB5 / two-tone white and black |
| Dark | #1B1D22 / #F5F7FA | #55ABFF / two-tone black and white |
| Transparent / Frosted Glass | System backdrop where supported, opaque text panel | Match system light or dark palette |

Use a distinct tick extending above and below the bar, labels and shapes alongside color, a visible focus outline, system text scaling and high-contrast system colors. Validate text contrast ≥4.5:1 and meaningful graphics ≥3:1. Try [DWM system backdrops](https://learn.microsoft.com/en-us/windows/win32/api/dwmapi/ne-dwmapi-dwm_systembackdrop_type) on compatible surfaces only. DWM backdrops may render their inactive fallback on windows that never activate, which this popup never does. The I-004 spike checks this. If incompatible with the window style, OS, transparency preference or performance gate, fall back to a tinted solid surface with an explanation in settings. Never sample the desktop for blur.

**P-007 · provider settings (revision 2).** Settings get one section per provider.
- **Claude:**
  - Sources: Claude app cache (primary, labeled unofficial) and Status line (where configured).
  - Trust mode.
  - A status line such as "Cached · Claude app · fetched 1 h 26 min ago". It is honest about age.
  - The refresh-interval control is **hidden in V1.0**, because no Claude pull source is enabled. Its future options and warning are specified in [architecture](ARCHITECTURE.md).
- **Codex:** Updates Automatic (recommended) or Manual only, the client version found, and the status line showing configured and effective cadence when they differ (for example "currently every 12 min · backing off").

The popup header shows a per-provider status chip: Live, Cached · age, Stale, Rate limited · until, Paused · action, Offline. Text always accompanies color. Manual refresh in the secondary menu is disabled with its reason during cooldown or when the budget is empty.

Settings stay compact. Include connections and last error, the Claude trust mode (Trusted Single Account by default, Strict optional) with a plain explanation, manual plan selection, appearance and position, notifications and thresholds, resource mode, startup, and local data deletion with scope confirmation. No charts, detailed analytics or browser. Windows references reviewed 2026-12-12.
