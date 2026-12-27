# 2026-12-21 · Codex · I-016 Windows polling fix

Owner-requested repair during preview review. Local branch `fix/I-016-silent-polling` started at dev `2611bc0` and fast-forwarded to the Gemini preview `8c43c9b`. Last verified code commit `ef32adf`. No changes to dev or main.

- [Owner requirement](../../DECISIONS.md) and [review record](../reviews/2026-12-21-I-016-silent-polling.md) cover the launcher, exact checks, compatibility risks and rollback.
- The rebuilt widget replaced the running local preview at `target\x86_64-pc-windows-msvc\release\aum-widget-spike.exe` after graceful close. The prior binary is beside it with suffix `.pre-silent`. Build artifacts are ignored.
- The original untracked `assets/icons/` and `user_report_images/` remain untouched. No logs or personal usage data added.
- Next steps are independent review and owner feedback during ordinary gaming. If focus loss recurs, correlate the foreground event with the parent PID and updater flag. Distinguish IDE launches from widget launches. Recheck all three installed providers after CLI changes.
- No merge, push or release authorized. Prepare sanitized history from dev before publication because older local P-008 commits contain personal usage values.
