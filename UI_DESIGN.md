# Windows widget design

P-004 · 2026-12-12 · The [owner decisions](DECISIONS.md) govern scope and input. Dimensions, timing, tray, menu details and visual treatments below are proposed defaults.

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

Target width 320–380 DIP, shortened by available work area. Anchor below and left of the selected icon, clear of other rings. Flip horizontally or vertically, then clamp. Show detected/manual/unknown plan, source and scope, per-row exceptions, exact localized reset and rounded countdown, the last verified success or “Received 8 min ago · age unverified”. Use “Waiting for Claude Code activity”, “Sign in using the provider”, “Reset pending confirmation” or “Limit unavailable” as applicable. Do not show a marker or implied elapsed duration without a trustworthy cycle. An empty provider state is never 0%.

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
- Immediately suppress on a fullscreen candidate on any foreground monitor. Recheck after 500 ms and restore after 3 s continuously clear. Use a 5 s fallback check for missed foreground transitions, coalesced with other wakes. Also suppress notices on lock, presentation, shell refusal or unknown notification state. Monitoring and freshness accounting continue. Do not activate a window over a game.
- Propose Auto / Force Low / Normal. Auto enters reduced mode on fullscreen or an OS [power-saving signal](https://learn.microsoft.com/en-us/windows/win32/power/power-setting-guids), exits after 60 s clear. Force Low persists through recovery. Normal overrides power saving only. Fullscreen always enforces reduced work and suppression. For training without a reliable OS signal use Force Low. Do not run a continuous GPU/process detector.
- Reduced mode uses the [slower scheduler](ARCHITECTURE.md), solid backgrounds, coalesced writes and zero hidden paints. No animation in any mode.

## Appearance and accessibility

| Theme | Surface / text | Quota fill / elapsed tick |
|---|---|---|
| Light | #FFFFFF / #172033 | #075CB5 / two-tone white and black |
| Dark | #1B1D22 / #F5F7FA | #55ABFF / two-tone black and white |
| Transparent / Frosted Glass | System backdrop where supported, opaque text panel | Match system light or dark palette |

Use a distinct tick extending above and below the bar, labels and shapes alongside color, a visible focus outline, system text scaling and high-contrast system colors. Validate text contrast ≥4.5:1 and meaningful graphics ≥3:1. Try [DWM system backdrops](https://learn.microsoft.com/en-us/windows/win32/api/dwmapi/ne-dwmapi-dwm_systembackdrop_type) on compatible surfaces only. If incompatible with the window style, OS, transparency preference or performance gate, fall back to a tinted solid surface with an explanation in settings. Never sample the desktop for blur.

Settings stay compact. Include connections and last error, appearance and position, notifications and thresholds, resource mode, startup, and local data deletion with scope confirmation. No charts, detailed analytics or browser. Windows references reviewed 2026-12-12.
