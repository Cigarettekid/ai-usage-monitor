# Motion design · I-004m

2026-12-12 · Claude. This spec puts into practice the owner's "Premium Motion Design and Interaction Refinement" brief and the owner-approved [I-004m plan](../project/handoffs/2026-12-12-I-004m-motion-plan.md), with the approval revisions listed in [DECISIONS.md](../DECISIONS.md).

- **Where it lives:** the `aum-widget-spike` crate (`motion.rs` holds the tokens, curves, animated values and motion mode).
- **Status:** the values are proposals until the owner has reviewed the feel in `--motion-demo`.

## 1. Principles
- **Motion explains state; it never decorates it.** Nothing moves without a cause:
  - launch;
  - a provider added;
  - a new reading;
  - a confirmed reset;
  - user input;
  - a theme or mode change.
- **Retarget, never queue.** Every animation continues from the value on screen. A new target mid-flight bends the motion; it never jumps or restarts from zero.
- **No idle rendering.** After a transition ends, the widget renders no frames, the frame thread exits, and the only timers left are the minute and expiry timers (while the popup is visible) and the refresh schedule.
- **Input always wins.** Hover, press, drag, menu and Escape are handled immediately, whatever is animating.
- **No fabricated values.**
  - Text and accessibility values show the real reading from the first frame.
  - Only the arc geometry animates.
  - An expected reset never moves a ring.
- **Visual interaction never refreshes a provider.** Hover, open, pin, switch, drag and theme changes cause no network or process activity.

## 2. Tokens and curves
All durations come from `motion::T` and all curves from `motion::Ease`. No other module hard-codes a duration.

| Token | ms | Use |
|---|---|---|
| INSTANT | 80 | pressed states, pin icon fade |
| FAST | 150 | hover intent, ring hover scale, content crossfade |
| CLOSE | 160 | popup close |
| NORMAL | 240 | popup open, menu open |
| LAYOUT | 280 | popup height, provider glide, stack reflow |
| PROGRESS | 350 | ring and bar update; adaptive 180–500 ms by size of change |
| RESET | 550 | confirmed reset |
| LAUNCH | 650 | launch reveal of arcs |
| STAGGER | 80 | per-provider launch delay |
| SNAP | 220 | edge snap after a drag |
| THEME | 220 | theme crossfade |

| Curve | Cubic bezier | Use |
|---|---|---|
| EASE_OUT | (0.16, 1, 0.3, 1) | entering, progress, hover |
| EASE_IN_OUT | (0.4, 0, 0.2, 1) | layout glides, resets, crossfades |
| EASE_IN | (0.4, 0, 1, 1) | leaving (popup close) |

No overshoot, springs or bounces.

**Adaptive progress duration:** a change of `d` percentage points lasts `clamp(180 + 8·d, 180, 500)` ms. A 1-point change takes about 190 ms; a 40-point change takes 500 ms.

## 3. Time and frames
- **Interpolation is time-based.** A value is a function of `now - start`, never of a frame count, so 60 Hz and 240 Hz monitors show the same motion; faster monitors just see more frames.
- **The roughly 40-frame budget per transition is a reference for 60 Hz, not a limit.**
- **Frame pump:** a thread waits on `DwmFlush` (display-paced) and posts one frame message at a time, with no backlog. It exits on its own when no app-drawn animation remains.
- **Compositor animations** (opacity, scale, translation, clip) run inside DWM and cost no app frames. They are built from the same curves as 12 piecewise cubic segments.

## 4. Which mechanism drives each transition

| Transition | Mechanism | App frames |
|---|---|---|
| Popup open and close: opacity, scale 0.96→1, 6 DIP translation toward the anchor, scale origin at the corner nearest the ring | DirectComposition animation | 0 |
| Ring hover 1.05, drag lift 1.02 | DComp scale transform around the ring center | 0 |
| Ring quick menu (right-click a ring) | Same window and open motion as the tray menu: placed where that ring's details open; fade + 0.96→1 scale over FAST from the corner nearest the ring (Reduced: fade only; None: immediate). Choosing Refresh closes it and replays that ring's launch (fade, rise, 0→used sweep); new data retargets from the current arc value. Other rings do not move. | as launch |
| Ring hover halo | Soft brand-colored glow in its own cached layer under the ring; opacity fade over FAST, retargeted from its current value so rapid re-hover never jumps. Replaces the hard selection ring, which overflowed the 44-DIP bitmap and was clipped flat. Every ring layer has a 4-DIP transparent bleed. | 0 (1 draw per size, DPI and theme) |
| Provider switch: glide and height | The popup window itself moves and resizes once per display frame over LAYOUT. The panel is drawn once at the larger height; a clip and a bottom cap (the same surface's bottom edge) give any shorter height. A compensating offset was rejected because the window bounds clip anything drawn outside them. | about 17 at 60 Hz (no redraw) |
| Content crossfade | Old and new content visuals, opacity over FAST | 0 |
| Ring arcs: launch, update, reset | App-drawn arc layer above a cached static layer (disc, tracks, logo) | about 20–40 at 60 Hz |
| Popup bars | Redrawn with the ring's animated value (same curve and start time) | shared with the ring frames |
| Theme change | New surfaces drawn once; old→new opacity crossfade over THEME | 1 draw |
| Edge snap | Stack window moved per display frame over SNAP (hit-testing matches) | about 13 at 60 Hz |
| Fullscreen hide | Every animation cancelled; hidden immediately | 0 |

**Visual quality during scaling:**
- logos are rendered into the static layer once per size, DPI and theme;
- hover scaling transforms that cached bitmap in the compositor;
- no SVG is reloaded and no bitmap is regenerated during interaction.

**Hit testing during transitions:**
- on open, the popup window is placed at its final position before the first frame, so hit-testing matches the destination;
- during a provider glide or edge snap, the window itself moves each frame, so hit-testing always matches what is visible;
- the footer pin control is inert while the popup glides;
- a hover-scaled ring is hit-tested on its unscaled square; the 5% growth stays inside the stack padding.

## 5. State machines

### Popup
`Hidden → Opening → Shown → Closing → Hidden`
- **Hover intent:** pointer enters a ring, then FAST (150 ms) of dwell → Opening.
- **Moving away cancels it:** leaving before the intent fires cancels the open.
- **Closing → Opening:** re-entering during a close reverses from the current opacity and scale.
- **Shown(A) → Shown(B):** hovering ring B while A is open reuses the popup: glide, height clip and content crossfade. It never closes and reopens.
- **Pinned:**
  - left-click on a ring pins or unpins that provider;
  - the footer pin button does the same;
  - a pinned popup ignores the grace dismiss;
  - Escape unpins and closes.
- **Grace corridor:** leaving both the ring and the popup arms a 300 ms dismiss; entering either cancels it.

### Rings
`Idle → Animating → Idle` per ring and per arc.
- A new reading retargets.
- Hover changes only the scale and the halo opacity, and never touches the arcs.
- Launch runs once per process and per newly added provider.

### Elapsed markers (I-004e)
Each ring carries two elapsed-cycle markers (outer = five hours, inner = weekly), drawn in the arc layer.
- **Sweep:** launch, provider addition and manual refresh build all four tweens (two arcs and two markers) from one template: same start, delay, duration (LAUNCH) and curve (EASE_OUT), `from` = 0. Markers therefore start at 12 o'clock and arrive with the arcs. The startup stagger delays the whole ring.
- **Repeated refresh:** a manual refresh while that ring's sweep is running is ignored, so the sweep is never restarted or queued.
- **Data update:** a marker moves only when its cycle position changed by at least `MARK_STEP` (0.002 turn), retargeting from the value on screen with `progress_duration`. On a confirmed reset it uses the arc's RESET / EASE_IN_OUT at the same instant.
- **Time passing:** the existing minute wake (`T_MINUTE`) now also runs while a marker is shown and the widget is visible. Each tick places moves under `MARK_GLIDE` (0.005 turn ≈ 1.8°) in one redraw and glides larger ones. A five-hour marker moves about 1.2° per minute; a weekly one moves about every 10 minutes. No timer runs when markers are off or none is shown.
- **Hidden marker:** awaiting a reset, a rolling or unknown cycle, or a missing window hides the marker. When it comes back without a confirmed reset, it is placed, not swept.
- **Style change:** the old and new looks crossfade in the arc layer over NORMAL (EASE_IN_OUT); turning markers on or off fades them. Positions are untouched.
- **Fullscreen exit and showing the widget again** place markers at the current time without a sweep.

### Drag
`Press → (past the drag threshold) Dragging → Release → Snap? → Idle`
- **Press** cancels any pending hover intent.
- **Dragging:**
  - hides an unpinned popup;
  - lifts the stack to 1.02;
  - suppresses hover.
- **Release:**
  - settles the lift back to 1.0;
  - clamps to the work area;
  - snaps to a near edge when edge snap is on.
- **Capture loss** restores the start position.

### Menu
- Opening the menu suspends hover dismissal.
- Closing it re-arms the grace dismiss if the pointer is elsewhere.

## 6. Interruption rules
1. A new reading mid-animation retargets from the current arc value.
2. Readings that arrive within the same frame are coalesced; only the last target counts.
3. Hover during a launch or update never restarts the arc.
4. A press cancels a pending hover intent.
5. A drag cancels popup transitions and hides an unpinned popup immediately.
6. Escape bypasses the grace period.
7. A theme change during a transition keeps every value and only crossfades the surfaces.
8. Fullscreen cancels every animation and the frame pump. Restoring fades in at the current values and never replays the launch.
9. Elapsed markers follow rules 1–8 with their arcs. A repeated manual refresh during a sweep lets the sweep finish.

## 7. Motion modes
`effective = min(user mode, Windows "Show animations", Low Resource override)`, where Full > Reduced > None.

| | Full (default) | Reduced | None |
|---|---|---|---|
| Popup | fade + scale + translate | fade only | immediate |
| Ring hover | 1.05 scale + halo fade | halo fade | halo shown immediately |
| Arc update | animated | animated, shorter (≤ 200 ms) | immediate |
| Launch | stagger + rise + sweep | fade only | immediate |
| Glide / clip / crossfade | animated | crossfade only | immediate |
| Drag lift | 1.02 | none | none |

- **Low Resource Mode** forces None while active and restores the user's mode afterwards.
- **The Windows setting** ("Animation effects", `SPI_GETCLIENTAREAANIMATION`) is read whenever a transition starts.
- **Follow Windows animations** (Settings, default on): when switched off, the widget's own Motion setting applies regardless of the Windows setting. The widget never changes the Windows setting, so other apps are unaffected. Low Resource Mode still forces None.
- **Finding (2026-12-12):** Animation effects are **off** on the owner's PC, so the live widget currently shows no motion; the earlier spike behaved the same way. The motion demo has a review-only override (on by default when Windows animations are off) so the owner can judge the feel. Whether the live widget should keep following the Windows setting is an owner question.

## 8. Warnings (C4)
- **Brand colors are kept:** Claude #D97757, OpenAI #10A37F.
- **At or above the warning threshold** (default 90% used):
  - the arc gets a small red end-cap dot;
  - the popup percentage turns red and adds the word "High";
  - color is never the only signal.
- **Configurable warning style** (menu): End-cap (default), Full arc, or Off.

## 9. Refresh interval setting
- **Choices:** each provider has 1, 5, 10 or 15 minutes, Custom (typed minutes, 1–1440, with − and + buttons) or Manual. The default is 5 minutes for both providers.
- **Saved to:** `%LOCALAPPDATA%\AI Usage Monitor\settings.txt`, including the last typed value.
- **Short Claude intervals:** under 5 minutes, a red warning appears under Claude's buttons. Each refresh runs Claude Code's `/usage`, which shares its rate limit with the owner's own `/usage`, so checks may fail.
- **Paused:** scheduled refreshes do not run while the widget is hidden for fullscreen or Low Resource Mode is on. Manual refresh always works.
- **Visual interaction never triggers a refresh.**
- **Resilience:** back-off, cooldown and the circuit breaker are a separate task before V1.0.

## 10. Owner review mode
`--motion-demo` runs on simulated data only, with no provider reads, no network and no Claude or Codex processes.
- **Right-click → Motion demo** lists the individual scenarios:
  - launch;
  - small and large updates;
  - burst retarget;
  - confirmed reset;
  - expected reset;
  - warning crossing;
  - provider add and remove;
  - theme change;
  - fullscreen hide and restore;
  - manual refresh of one ring, rapid repeated refresh, next elapsed marker style, time passes (markers move).
- **Replay** repeats the last scenario.
- **Stop** cancels every running animation and leaves the widget idle.
- **Override Windows setting** (review only) shows motion even when Windows animation effects are off.
- **Review aids:** `--scenario N` runs scenario N (0–13) at startup; `--marker tick|dot|cutout|off` sets the marker style for one run without saving it; `--menu --menu-page settings|demo` opens a menu page; `--log-frames FILE` appends the frame count and duration of each frame-pump run.

## 11. Performance
Measured 2026-12-12 on the owner's PC (WARP renderer, 270 Hz monitor, release build):
- arc-layer frame for both rings: median 0.07 ms, p95 0.12 ms; static-layer redraw: median 0.09 ms;
- popup open (layout, draw, commit): median 3.2 ms;
- launch sweep: about 220 frames over 810 ms (271 fps, display-paced), so about 15 ms of CPU in total;
- settled with the popup pinned open: 0.0000% CPU over 30 s, 13.3 MB private, 26.8 MB working set.

Targets:
- **Arc frames:** about 0.1 ms each on WARP.
- **Popup open:** compositor only.
- **Settled:** 0 frames and 0% CPU.
- **Measure:** frames per transition, CPU time and peak working set (A15), at 100/150/200% DPI and on 60 Hz and high-refresh monitors.
