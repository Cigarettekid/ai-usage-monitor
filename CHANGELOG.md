# Changelog

## Unreleased — I-004 UI spike, interim (2026-12-12)
- Add the disposable native widget spike: ring stack, detail popup, compositor-driven motion, pin/drag/menu, light, dark and glass themes, live data. WARP renderer by default (about 50 MB less memory than hardware D3D at the same draw speed).

## Unreleased — I-001 qualification setup (2026-12-12)
- Add the Rust workspace: domain model, read-only Claude cache, status-line and Codex app-server readers, a directory watcher, and the `aum-qualify` evidence CLI. 41 tests. No credentials read; OAuth endpoint not implemented.

## Unreleased — planning review (2026-12-12)
- Revise P-007 per owner Q7/Q9/Q10/Q11: client cache primary, endpoint disabled, reusable resilience components, configured versus effective interval, event-driven file monitoring, I-000b cache investigation.
- Propose P-007 per-provider collection and refresh (Claude usage endpoint gated off, 429 design, Codex event-first) and record a source-level onWatch review.
- Draft P-006 plan revisions from owner responses, and record the I-000 evidence report: Codex read feasible; Claude status line does not run in the VS Code panel; official client usage cache found.
- Add Claude's independent P-004a review: recommends approval with amendments and an owner-assisted evidence spike before I-001. Design documents unchanged.
- Refine the visual design for a minimalist appearance and smooth transitions. Add motion, reduced-motion and frame pacing checks.
- Preserve the original package in local Git. Record owner resolutions for Q15, P02 and P09.
- Add dated provider research, proposed design, security and performance gates, task breakdown and acceptance plan. No product release.

## Unreleased — planning package v0.6 (2026-12-12)
- Preserve approved requirements and deferred Q15 from v0.5.
- Add shared cross-agent instructions, session recovery records, Git bootstrap and workflow guidance.
- No application release or implementation yet.
