# Current status

2026-12-12 · **Astra coding I-004**. See [launch guide](../README.md) for the current preview. **The plan is approved.**

- **I-001** is in review on feat/I-001-qualification ([results](reviews/2026-12-12-I-001-results.md)).
- **I-004 UI spike** is in progress on feat/I-004-ui-spike, cut from I-001 ([interim](reviews/2026-12-12-I-004-spike-interim.md)):
  - hover animates rings, click opens details, Pin/Unpin lives inside and right-click includes Widget size.
  - earlier build with the WARP renderer idled at 7.8 MB private memory and 0% CPU.
- **I-000b** continues; the owner tests after the reset.
- The Windows preview now runs Claude Code /usage every five minutes and on request. A live command test advanced the local cache. Restart the previous widget to use the new executable.

dev is at fb8bf2f, main at b2fa913. No remote, no push. Merges need owner approval.
