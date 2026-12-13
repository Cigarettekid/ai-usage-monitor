# I-004m · Premium motion and interaction refinement: work plan

2026-12-12 · Claude. This is a plan only: no code is changed until the owner approves it. Source: the owner's "Premium Motion Design and Interaction Refinement" brief, pasted 2026-12-12.

## 1. Where the branch stands

**Branch:** `feat/I-004-ui-spike` at `148f1ae`. It is three commits by Astra after Claude's handover (`b356aa1`). Not merged, not pushed.

**Re-verified by Claude today, with no code changed:**
- `cargo fmt --all --check` passes.
- `cargo clippy --workspace --all-targets --offline -- -D warnings` is clean.
- `cargo test --workspace --offline`: 52 passed, 2 ignored. The ignored tests are Windows checks run on demand, including the live `/usage` test.

### What Astra changed

**`fead43e` · interaction and size**
- Left-click opens details; the pin moved into the panel footer.
- Hovering grows the ring and sweeps its arcs once.
- Right-click → Widget size offers 36, 44, 52, 60 or 72 DIP, saved locally.

**`4a78220` · documentation**
- UI_DESIGN, PRODUCT/UI_UX requirements, ACCEPTANCE, DECISIONS, README and the records were updated for click-to-open, remaining rings and the hover sweep.
- The README describes launching a root `AI Usage Monitor.exe`. It is ignored by `*.exe` and not tracked, which is correct.

**`148f1ae` · Claude refresh**
- New `claude_refresh.rs` runs the installed `claude.exe` in its documented non-interactive mode:
  `-p /usage --safe-mode --no-session-persistence --tools "" --output-format json`.
- It runs in a hidden window with output discarded, with Anthropic credential variables removed from its environment.
- It runs at startup, every 5 minutes, and on Right-click → Refresh Claude.
- The decision is recorded as owner-requested.

### Claude's review notes on `148f1ae`
These are not blockers; they are recorded for owner awareness.

- **Probably no quota is used.** Astra's probe found that `-p /usage` reported zero model output and zero cost, so the concern Claude raised earlier ("`-p` sends a prompt to the model") appears not to apply to this built-in command. It should be re-verified whenever Claude Code updates, because the behavior is undocumented.
- **This is endpoint polling through the official client.** It calls Anthropic's usage endpoint 12 times an hour. It shares a rate limit with the owner's own `/usage`, and the code does not yet distinguish a 429 or failed run from success. The resilience components (back-off, circuit breaker) were designed for exactly this, but they are not wired in.
- **The helper's cost is unmeasured.** `claude.exe` is a 309 MB binary started every 5 minutes. Its CPU, memory and time per run are probably the largest resource cost of the whole widget. §15 of the brief requires measuring helper processes, so this goes into the measurement phase below.
- **It does not pause.** The timer keeps running during fullscreen or Low Resource Mode. Neither exists yet in the spike; this will be wired when they do.
- **Leftover file:** `target/AI Usage Monitor-fead43e.exe` is an old copy kept while an instance was running. It is harmless and ignored by Git.

## 2. Conflicts between the new brief and earlier decisions
The brief changes several things decided earlier today. Claude's planned resolution is given for each; items marked **ask** need the owner's word before implementation.

| # | Earlier decision (and where it is implemented) | New brief | Planned resolution |
|---|---|---|---|
| C1 | Rings show **remaining** (owner 2026-12-12; `087287c`, UI_DESIGN in `4a78220`) | §3: rings show **consumed** | Follow the brief and revert to consumed, matching the original Round 2 wording. |
| C2 | Hover sweeps the arcs (`087287c`, `fead43e`) | §4: never restart ring animations on hover | Remove the hover sweep. Arcs animate only at launch, on new readings and on confirmed resets. |
| C3 | **Left-click** opens details; hover only grows the ring (`fead43e`) | §4: a 150 ms hover intent reveals the popup | **Ask.** Proposal: hover reveals (as the brief says) and click pins/unpins (the original Q15). The footer pin button stays as a second route. |
| C4 | Red when less than 10% remains (`087287c`) | §11: never permanently replace brand colors with warning colors | **Ask.** Proposal: the arc keeps its brand color. At 90% used or more, show a small red end-cap dot on the arc, red percentage text in the popup, and one gentle emphasis when the threshold is crossed. |
| C5 | "Never animate through invented values on startup" (original UI_DESIGN) | §3: launch sweeps from 0 to consumed | Follow the brief, at launch or provider addition only. Text and accessibility values show the real number from the first frame. |
| C6 | Single "Reduce motion" toggle | §14: Full, Reduced and No Motion modes | Replace the toggle with a three-way segmented control in the menu. |
| C7 | Popup zoom 0.90→1 over 380 ms (`087287c`) | §4: 0.96→1, 220–260 ms, 4–8 DIP translation | Follow the brief. |
| C8 | Hover grows the ring to 1.10 (`087287c`) | §4: 1.04–1.06, without moving neighbors | Follow the brief: 1.05, compositor transform only. |

## 3. Design approach

### 3.1 Central motion system (brief §2)
A new `motion` module becomes the only place where timings and curves live.
- **Tokens:**
  - INSTANT 80 ms, FAST 150, NORMAL 240, LAYOUT 280;
  - PROGRESS 350 (adaptive 180–500), RESET 550, LAUNCH 650, STAGGER 80.
- **Curves:** EASE_OUT `(0.16, 1, 0.3, 1)`, EASE_IN_OUT `(0.4, 0, 0.2, 1)`, EASE_IN `(0.4, 0, 1, 1)`. They use the existing cubic-bezier evaluator and its compositor approximation (piecewise Hermite segments).
- **Semantic transitions** map each named transition to a token, a curve and a mechanism: `PopupOpen`, `PopupClose`, `ContentSwap`, `RingProgress(delta)`, `RingReset`, `LaunchReveal`, `DragLift`, `ThemeFade`, `StackReflow`, `FullscreenHide`. Nothing else may hard-code a duration.
- **`Animated<f32>`** is a value with a current curve. `retarget(to)` always starts from the value currently on screen: no zero dips and no queued animations. It also reports whether it is still running.
- **Motion mode:**

  `effective = min(user mode, Windows animation setting, Low Resource override)`

  where Full > Reduced > None. Low Resource Mode lowers the level only temporarily and restores it afterwards.
  - **Reduced:** opacity fades and progress changes only; no scale, translation or stagger.
  - **None:** every change is immediate.

### 3.2 Which mechanism drives each transition
The aim is the fewest app-rendered frames.

| Transition | Mechanism | App frames |
|---|---|---|
| Popup open and close (opacity, scale 0.96→1, 6 DIP translation, origin at the corner nearest the ring) | DirectComposition animations | 0 |
| Ring hover 1.05 and drag lift 1.02 | DComp scale transform | 0 |
| Provider switch: glide to the new anchor | The window moves instantly while the visual gets a compensating offset that animates to 0, so it appears to glide with no per-frame `SetWindowPos` | 0 |
| Provider switch: height change | The window is sized to the larger panel; an animated `IDCompositionRectangleClip` reveals or hides the bottom edge | 0 |
| Content crossfade (120–150 ms) | Two content visuals, opacity out and in | 0 |
| Popup progress bars | Each bar fill is its own visual with an animated ScaleX, using the same curve and start time as its ring, so they stay in step | 0 |
| Ring arcs (launch, update, reset) | App-drawn. Each ring is split into a **static layer** (disc, tracks and logo, drawn once and cached) and an **arc layer**; only the arc layer that changed is redrawn per frame, paced by the display (`DwmFlush`; `DCompositionWaitForCompositorClock` on Windows 11). The frame thread exists only while an arc animates. | about 20–40 per transition, about 0.1 ms each |
| Theme change | Draw the new theme into fresh surfaces once, then crossfade old to new over 220 ms. Claude orange stays unchanged; the Codex logo crossfades white↔black naturally. The glass backdrop cannot animate, so it switches at the midpoint. | 1 draw |
| Stack reflow (provider added or removed) | Visual offsets animate; the window is resized to its final size before or after the animation, depending on direction | 0 |
| Edge snap after a drag (optional) | Compensating offset as for the switch, about 220 ms | 0 |
| Fullscreen hide | 120 ms fade then `SW_HIDE`, or immediate when needed; every animation and the frame thread are cancelled | 0 |

### 3.3 Rules carried through every phase
- **Never replay without cause:**
  - the launch sweep runs once per process and per newly added provider;
  - returning from fullscreen fades in using the current values;
  - a theme change never re-sweeps.
- **Usage changes:**
  - only the ring whose value changed animates;
  - duration scales with the size of the change: under 5 points ≈ 200 ms, larger up to 500 ms;
  - readings arriving mid-animation retarget from the current position;
  - a burst within one frame is coalesced.
- **Resets:**
  - a confirmed reset (a fresh reading in a new cycle) animates down over 550 ms;
  - an *expected* reset (only the timestamp has passed) never moves the ring and shows "awaiting a fresh reading";
  - no flash, pulse or celebration.
- **No fabricated values:**
  - with no valid reading, draw the tracks with the logo and a quiet unavailable or loading state, and never a 0% arc;
  - while refreshing, keep the last valid arcs; no spinners over data.
- **Interaction:**
  - hover, drag, click and menu are mutually exclusive: drag suppresses hover;
  - a pending hover intent is cancelled when a press begins;
  - the menu suspends hover dismissal.
- **Visual interactions never cause network or process activity** (no refresh on hover).

## 4. Phases
Work goes on a new branch `feat/I-004m-motion`, cut from `feat/I-004-ui-spike`, with one small reviewable commit per phase. Each phase ends with fmt, clippy -D warnings, tests and a resource check.

| Phase | Work | Brief § |
|---|---|---|
| **P0 Spec** | `docs/MOTION_DESIGN.md`: principles, tokens, curves, transition table (§3.2), state machines (popup Hidden→Opening→Shown→Closing with reversal; ring Idle→Animating; drag; menu), interruption rules, per-mode behavior, performance budget. Update UI_DESIGN, ACCEPTANCE (expand A12a with the §16 list), DECISIONS (C1–C8 outcomes), TASKS (add I-004m) and HANDOVER. | 1, 2, 17 |
| **P1 Motion core** | The `motion` module (tokens, curves, `Animated`, motion mode, effective-level logic) and the frame scheduler with automatic stop. Unit tests: continuity on retarget, no dip to zero, adaptive duration, mode downgrade, termination. | 2, 13, 14, 15 |
| **P2 Rings** | Consumed semantics (C1), static and arc layers, cached logo bitmap, per-ring arc animation, the warning treatment (C4), the unavailable and loading state. | 3, 6, 7, 11 |
| **P3 Launch** | Fade-in of logos and tracks with a 4–6 DIP rise, 80 ms provider stagger, arcs 0→consumed over 650 ms once valid readings arrive. No popup at launch. | 3 |
| **P4 Hover and popup** | 150 ms hover intent, ring 1.05, popup 0.96→1 with 6 DIP translation and fade (240 ms open, 160 ms close), corner origin, boundary-aware placement, grace corridor, no focus stealing, bars at their final values on open, reversible open and close. | 4, 13 |
| **P5 Provider switch** | Reuse the popup: compensating-offset glide, content crossfade (140 ms), clip-animated height (280 ms), data tied to the provider throughout. | 5 |
| **P6 Updates and resets** | Retargeting ring and bar sync, adaptive duration, coalescing, confirmed-reset animation, a timer for countdown labels only (minute boundaries while visible). | 6, 7 |
| **P7 Drag and snap** | 1.02 lift on drag start, direct tracking, settle after release; optional edge snap (on by default) with a menu setting; hover suppressed while dragging. | 8 |
| **P8 Themes, stack, fullscreen** | Theme crossfade, provider add/remove reflow, fullscreen hide and restore without replay. The spike has no real fullscreen detector yet, so a `--simulate-fullscreen` hook is used until I-012. | 9, 10, 12 |
| **P9 Motion modes** | Full / Reduced / None segmented control, Windows setting respected, Low Resource override with restore. | 14 |
| **P10 Measure and verify** | See section 5. | 15, 16 |
| **P11 Owner demo** | A `--motion-demo` mode loops a scripted sequence on the widget alone: launch, hover, switch, update up and down, confirmed reset, drag lift and snap, theme change, mode change. The owner can judge the feel without waiting for real usage changes. Timings are tuned from the owner's feedback. | 17 |

## 5. Verification plan (brief §15–16)
- **Automated, without touching the real mouse:**
  - a test mode posts synthetic `WM_MOUSEMOVE`, button and leave messages to the widget's own windows, to script every §16 sequence (rapid hover, icon↔popup corridor, switching, drag);
  - assertions run on the state machines and on an animation log (start, retarget and end events with timestamps and frame counts).
- **Idle proof:** after each sequence, 10 minutes idle must show 0 app frames, no frame thread, no timers apart from the single expiry and minute timers, and about 0% CPU.
- **Per-transition cost:** frames rendered, total CPU time and peak working set for each transition; GPU/DWM time via ETW or `typeperf` GPU Engine counters where available.
- **Helper processes:** cost per Codex read and per Claude `/usage` run (CPU seconds, peak memory, duration). The total footprint is reported with and without the 5-minute Claude refresh.
- **Display matrix:** 100%, 150% and 200% DPI; 60 Hz and the owner's high-refresh monitor; Windows animations off; Low Resource Mode on.
- **Screenshots:** the widget region only, never the full screen.
- **Owner review:** P11 demo plus live use. Feel and timing are judged by the owner; Claude reports the measurements.

## 6. Risks
| Risk | Mitigation |
|---|---|
| DirectComposition cannot animate a window's position or size | Compensating offsets and clip animations, as in §3.2; size changes are pre-sized. |
| Arc frames need app rendering | Small surfaces drawn with WARP (about 0.1 ms each); the frame thread runs only while animating; budget is 40 frames per transition. |
| The glass backdrop cannot crossfade | Switch at the midpoint of the fade; the tinted-solid fallback is unchanged. |
| A 150 ms hover intent opens the popup by accident | Tune with the owner (P11); the grace corridor stays. |
| A warning state that is too subtle once the arc keeps its brand color (C4) | Owner review; color is always accompanied by text. |
| Background Claude `/usage`: rate limit, cost, behavior change between versions | Measure in P10. Recommend wiring the existing resilience design (back-off, breaker, pausing during fullscreen and Low Resource) as a follow-up task, separate from motion. |
| Scope creep | Motion only: no new data sources, no browser engine, no changes to the provider architecture. |

## 7. Questions for the owner before P2
1. **C3:** hover reveals details and click pins, or keep click-to-open?
2. **C4:** at 90% used or more, keep the brand-colored arc with a red end-cap dot and red popup text, or turn the whole arc red?
3. **Edge snapping:** on or off by default?
4. **Default motion mode:** Full (recommended), unless Windows animations are off.
5. **The background Claude refresh:** keep 5 minutes, or make it a setting (5 / 10 / 15 / manual) once its measured cost is known?

## 8. Out of scope
- Accessibility (AccessKit/Narrator), keyboard focus mode, tray, single instance and the real fullscreen detector. These remain separate I-004 or later items, and motion is designed so they can plug in.
- Merging or pushing: both require owner approval.
