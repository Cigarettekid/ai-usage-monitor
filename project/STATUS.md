# Current status

2026-12-27 · **v0.4.0 packaged locally, not published** on `chore/release-0.4.0` (Gemini ring and silent polling). No merge, tag, push or GitHub release yet: owner approval, independent review of I-016 and a sanitized history are needed first. The project-folder `AI Usage Monitor.exe` is now v0.4.0. [Handover](HANDOVER.md).

2026-12-21 · I-016 silent polling fix in review on `fix/I-016-silent-polling`. Rebuilt and restarted the local preview. [Verification and limitations](reviews/2026-12-21-I-016-silent-polling.md). No release change.

2026-12-13 · **v0.3.0 released** (elapsed-time markers on the rings). Public repository https://github.com/Cigarettekid/ai-usage-monitor. Releases are kept in `release\<tag>\` (built by `release\package.ps1`, listed in [release/RELEASES.md](../release/RELEASES.md)) and on the GitHub Releases page: v0.1.0-preview, v0.2.0, v0.3.0. Not V1.0 (owner keeps 0.x until the V1.0 checklist passes). See the [launch guide](../README.md).

- **I-004e (2026-12-13):** elapsed-time markers on both rings, in three styles (Radial tick default, Small dot, Cutout) with an on/off switch. They sweep from 12 o'clock in step with the arcs. Owner review OK; merged to dev and main and released as v0.3.0 ([results](reviews/2026-12-13-I-004e-results.md)).
- **I-004m:**
  - feat/I-004m-motion (head 9e81e88), merged to dev and main;
  - [results](reviews/2026-12-12-I-004m-results.md) and [motion spec](../docs/MOTION_DESIGN.md);
  - follow-ups done in review: Follow Windows animations, tray icon, refresh intervals 1/5/10/15/Custom/Manual, soft hover halo, ring right-click refresh menu, gauge app icon;
  - the owner said "everything is good right now" (2026-12-12); 60 Hz and 150/200% DPI checks remain.
- **I-004 UI spike:** branch feat/I-004-ui-spike ([interim](reviews/2026-12-12-I-004-spike-interim.md)), continued by I-004m.
- **I-001:** in review on feat/I-001-qualification ([results](reviews/2026-12-12-I-001-results.md)).
- **I-000b:** continues. Owner reset test still pending.
- **P-008 / I-016 (owner P0, 2026-12-17):** Gemini through Antigravity, implemented (G1–G5) on `feat/I-016-gemini-provider` and in owner everyday-use review. The local Release build is at `target\x86_64-pc-windows-msvc\release\aum-widget-spike.exe`. See the [results](reviews/2026-12-17-I-016-results.md) for measurements and limitations. Not merged, pushed or released. Before publication, remove the personal usage values from the local P-008 commits.
- **I-000b.1 (deferred 2026-12-17):** Claude Desktop and standalone CLI parity is incomplete and parked for future development. A Desktop-only PC showed an old, stale reading and no refresh. Test guide ready, tests not run. [Windows client assessment](../PROVIDER_CAPABILITIES.md#claude-on-windows--2026-12-13).
- **I-004r:** Claude refresh resilience, TODO before V1.0.

main and dev are pushed to origin. New work: branch from dev. Merges and releases need owner approval.
