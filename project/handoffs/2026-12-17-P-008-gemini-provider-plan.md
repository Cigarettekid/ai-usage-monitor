# P-008 · Gemini (Antigravity) provider plan

Claude · 2026-12-17 · **Local preview, updated following the [owner decision](../../DECISIONS.md).** Begin at G1. G0 is cancelled. The owner will evaluate the preview during normal use.
Based on the [feasibility findings and probe](../reviews/2026-12-17-gemini-feasibility.md).

## Owner requirements (2026-12-17)

1. Add Gemini as a third provider next to Claude and Codex, read from **Antigravity** (the owner uses the Antigravity VS Code extension).
2. **Same UI** as the other two: a ring in the stack, the same details popup, hover, pin, right-click refresh, motion and elapsed markers.
3. **Same settings** as the other two: a Gemini refresh row with the same choices.
4. Brand color **Steel Blue** (`#4682B4`), Antigravity's main color.
5. A mark in the middle of the ring: see [§ 4](#4-the-mark-in-the-middle).

## 1. Data source

| Item | Plan |
|---|---|
| Command | `agy.exe usage --output-format json`: official, read-only, prints quota without starting an agent turn (probe: 0 turns, 0 tokens) |
| Where `agy.exe` is found | `%USERPROFILE%\.gemini\bin\agy.exe` (the copy the Antigravity extension manages). No PATH search, no shell scripts. Must be an absolute path to a regular file |
| Version | Run `agy --version` once per discovery; accept the qualified range (1.6.x at first, as tested). Older than 1.5.22 has no `usage` command: show "Update Antigravity" |
| How it runs | Same as the Claude launcher: hidden window, temp folder as working directory, no stdin, 15 s timeout then kill, one request in flight. Remove `GEMINI_API_KEY`, `GOOGLE_API_KEY` and `GOOGLE_APPLICATION_CREDENTIALS` from its environment so it uses the signed-in account (`usage` is unavailable with an API key) |
| What is read | Only `status`, `num_turns`, `usage.total_tokens` and `command.data.groups[].buckets[]` (`id`, `window`, `remaining_fraction`, `reset_time`). The `response` text and `conversation_id` are ignored and never logged |
| **Safety stop** | If a reply ever shows `num_turns > 0` or tokens > 0 (a future CLI that spends quota), treat it as an error, stop automatic Gemini refresh and say why in the details |
| Never | Private Google endpoints, OAuth tokens, files under `.gemini` other than running `agy.exe`, scraping gemini.google.com. The widget never deletes Antigravity's files |

## 2. Mapping to the ring

| Antigravity | Widget |
|---|---|
| Group | The ring shows the **"Gemini Models"** group (bucket ids starting `gemini-`). Other groups, if they appear (for example non-Google models), are listed as extra rows in the details only (open question Q-G1) |
| Bucket `window: weekly` | Inner arc and the "Weekly" row |
| Five-hour bucket (Pro and Ultra, not on the owner's tier today) | Outer arc and the "Five hours" row, once its `window` value is seen in real output |
| No five-hour bucket | Outer track drawn as "not provided" (broken track), never a 0% arc. Same rule as today |
| `remaining_fraction` | Used = 1 − remaining, shown like the others ("40% used · 60% left") |
| Missing `remaining_fraction` | Row shows "Limit unavailable", never 0% (the CLI changelog says it omits the field when unknown) |
| `reset_time` | Reset countdown and local reset time, like Codex |
| Elapsed marker | Qualify each window independently. Hide the marker while the cycle duration or reset is unverified, or if the expected reset has passed without confirmation. |
| Freshness chip | Show time since the last successful check. Use “Live” only for verified fresh data. A failure cannot reset the displayed age. |
| Plan label | "Unknown plan": the output has no tier name |

## 3. UI: same as Claude and Codex

- **Stack:** three rings, top to bottom Claude, Codex, Gemini. Drag, snap, sizes 36–72, hover grow and halo, pin, Escape, right-click → "Refresh Gemini", launch stagger (80 ms per ring) and elapsed markers all work unchanged. The stack window grows by one ring.
- **Details popup** uses the same layout. Show Gemini, the mark, plan label, freshness, Weekly and Five hours when present. Show the Antigravity CLI source, effective schedule or pause reason and right-click refresh action in the footer.
- **Color:** Steel Blue `#4682B4` for the arcs, halo, pin badge and Live chip, like Claude orange and OpenAI green. Contrast is about 4.1:1 on both the light (`#FFFFFF`) and dark (`#1B1D22`) surfaces, above the 3:1 needed for graphics. Steel Blue is close to the light theme's accent blue (`#075CB5`, used for switches); the arcs never sit next to switches, so this is acceptable, but the owner should judge it on screen.
- **States (same wording style as the others):** "Antigravity not found on this PC", "Sign in to Antigravity", "Update Antigravity (needs 1.5.22 or later)", "Quota unavailable while signed in with an API key", "Gemini check failed".
- **Tray:** the glyph stays Claude five hours (outer) and Codex five hours (inner); the tooltip gains a Gemini line ("Gemini · weekly 40% used"). Open question Q-G3.

## 4. The mark in the middle

The repository never stores provider logos: the widget loads them at runtime from the provider's installed extension ([logo.rs](../../crates/aum-widget-spike/src/logo.rs)). The Antigravity extension ships **`img/logo.svg`** (420 bytes, one path, `fill="currentColor"`). Plan:
- Load it from the newest `google.google-antigravity-*` extension folder, the same way as Claude's and Codex's marks.
- Replace `currentColor` with Steel Blue in memory before parsing (the file on disk is untouched), so the mark matches the arcs in every theme.
- If the file is missing, fall back to the text monogram "Gm", as the others do.

So **you don't need to provide one**. If you'd rather use a different mark (for example the Gemini sparkle), give me an SVG and say where it comes from; we would still load it at runtime or keep it out of the public repository, as with the others.

## 5. Settings: same as Claude and Codex

- New row **"Gemini refresh, minutes"** with 1 | 5 | 10 | 15 | Custom | Manual, typed minutes 1–1440 with −/+, proposed preview default **15 minutes** (Q-G2), saved as `gemini_interval=` and `gemini_custom=`. Show the effective interval in details.
- Under 5 minutes, a warning in the same style as Claude's: "⚠ Under 5 min starts Antigravity's CLI very often (about 2 s and up to 190 MB each time, and one log file per check)."
- Paused in fullscreen and Low Resource Mode; Manual means no timer. Hover never triggers a read. All existing settings (theme, size, motion, markers, warning style and threshold, snap) apply to the Gemini ring automatically.

## 6. Costs and the log-file issue

- The probe measured about 2.3 s per read, 250 ms CPU and a peak near 192 MB for the helper alone. Report total costs and any unmeasured cases per the [review](../reviews/2026-12-17-P-008-astra.md).
- **Each observed read left a 17–34 KB log file** in `.gemini\antigravity-cli\log\`. Continuous polling would produce about 288 files per day at 5 minutes or 96 at 15 minutes, before any cleanup by the CLI. Long-term retention is unknown. Leave Antigravity's files alone.

## 7. Work breakdown for the preview

| Step | Work | Done when |
|---|---|---|
| G1 | Domain: `ProviderId::Gemini`, source kind "Antigravity CLI", parser for the JSON with fixtures from the probe (weekly only, five-hour and weekly, extra group, missing fraction, unknown window, non-zero turns, malformed) | Parser tests pass |
| G2 | Launcher: discovery, version check, run with timeout and environment rules, safety stop | Unit tests plus one ignored live test |
| G3 | UI: third ring, Steel Blue, mark loading with recolor, details texts, ring menu, tray tooltip; remove places that assume exactly two providers | Windows interaction test covers three rings |
| G4 | Settings row, persistence, warning; docs (capability matrix, UI design, motion spec, decisions, acceptance A23) | Settings tests pass |
| G5 | Run automated checks, verify the build and report resource measurements and remaining uncertainties. Keep elapsed markers hidden for unverified cycles. | Local Release executable ready for everyday use and owner feedback |

## 8. Acceptance (proposed A23)

Use G1 fixtures. A missing or failed CLI never shows 0%. Weekly-only shows the broken outer track. No scheduled reads while paused or in Manual and no reads on hover. Missing or nonzero turn or token counters pause automatic refresh. The three-ring stack drags, snaps and resizes without clipping. Show markers only after cycle verification. Check contrast in Light, Dark and Glass. Report measured idle cost.

## Open questions for the owner

- **Q-G1** Ring shows only "Gemini Models"; other groups as details rows? *Recommended: yes.*
- **Q-G2** Default Gemini interval 5 minutes like the others, or 15 because of the log files? *Astra recommends 15 minutes for the preview.*
- **Q-G3** Tray glyph unchanged with Gemini in the tooltip only? *Recommended: yes.*
- **Q-G4** If Antigravity isn't installed, show the Gemini ring with "?" like the others, or hide it? *Recommended: hide it when not installed, so users without Antigravity see no change.* This differs from Claude and Codex, which always show.
- **Q-G5** Mark: Antigravity's installed logo recolored Steel Blue (recommended), or another mark you provide?
