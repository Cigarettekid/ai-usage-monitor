# Latest handover

2026-12-12 · Claude · I-004 spike started in parallel (owner request) → owner interaction pass.

**Branches** (no remote, no merge):
- feat/I-001-qualification: I-001 code, records and the owner guide PDF.
- feat/I-004-ui-spike: cut from feat/I-001-qualification; the spike lives in crates/aum-widget-spike.

**How to run the spike:** `target\release\aum-widget-spike.exe`.
- Default is live data; add `--demo` for sample data and `--theme light|dark|glass` for a theme.
- Right-click a ring for the menu and Quit.
- Review aids: `--open N --pin` opens details at startup; `--bench FILE` times popup draws; `--gpu` uses the hardware renderer.

**Next for I-004:**
- AccessKit with Narrator.
- Keyboard focus mode.
- Mixed-DPI test.
- Owner verdicts on glass, default position and inner-ring legibility (see the interim review).
- Then the feasibility record for Astra.

**Still open elsewhere:**
- The owner's post-reset I-001 test.
- The I-000b checks.
- Approval to merge I-001 into dev.
