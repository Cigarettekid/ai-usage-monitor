# Claude OAuth usage endpoint assessment

2026-12-12 · Claude Opus · Owner request to reconsider `GET https://api.anthropic.com/api/oauth/usage` for read-only personal monitoring. Documentation and public-source research only. No credentials were accessed, no endpoint was called and nothing was implemented. The architecture is unchanged pending owner decision. This is not legal advice.

## Recommendation

**Do not adopt the OAuth endpoint, not even as an opt-in experiment, until Anthropic provides an authorization path.** No acceptable authorization mechanism exists today. Separately from policy, there are two technical problems:

- It cannot deliver independent monitoring while Claude Code is closed for longer than an access token lasts.
- It can break the official client, either by triggering per-token 429s or by consuming its single-use refresh token.

Keep the documented status line plus the unofficial client cache (owner Q7). Reserve an adapter slot for an official usage interface. The owner may ask Anthropic for written permission or file a feature request.

## Findings

| Question | Finding | Status |
|---|---|---|
| Permitted? | [Legal and compliance](https://code.claude.com/docs/en/legal-and-compliance), "Authentication and credential use": OAuth is "designed to support ordinary use of Claude Code and other native Anthropic applications", and "developers may not collect, store, or intermediate Claude.ai credentials or session tokens". The section has **no read-only, monitoring or personal-use exception**. A non-Anthropic app reading the bearer token from `.credentials.json` and calling an Anthropic endpoint falls outside the stated purpose. Anthropic "reserves the right to take measures … without prior notice". Third-party reports describe server-side enforcement against subscription tokens used outside Claude Code since January 2026 (inference use). No report specifically covers the usage endpoint. | Text verified. Applying it to personal read-only use is our interpretation: not explicitly allowed, not explicitly addressed. |
| Official auth mechanism | None for this endpoint. The endpoint is undocumented. [`claude setup-token`](https://code.claude.com/docs/en/authentication) issues a one-year OAuth token for running Claude Code in CI and scripts. Its scopes are undocumented, and using it in our app would still mean the app stores a Claude.ai credential. Credentials live in `%USERPROFILE%\.claude\.credentials.json`. | Verified. setup-token scope for this endpoint is unknown. |
| Request shape | Bearer access token plus `anthropic-beta: oauth-2025-04-20`. Some projects also report a `User-Agent: claude-code/<version>` requirement, which would mean impersonating the official client. | Community sources only |
| Rate limits | [Issue #31021](https://github.com/anthropics/claude-code/issues/31021) (Mar 2026, Claude Code 2.1.69): persistent `429 rate_limit_error` with valid tokens "regardless of retry interval", and **`/usage` in Claude Code also failed**. It was closed as a duplicate of #30930 with no staff reply or official fix. A commenter claims limits are per access token. Another workaround uses Claude Desktop web cookies, which is worse on policy. | Reports verified as published. The cause is unconfirmed. |
| Reliability | Undocumented and unversioned. The cached response has about 25 codenamed keys that change often (I-000). Monitors warn it "can change or be blocked at any time". | High risk |
| Token expiry | Access tokens are short-lived. Refreshing requires the refresh token, and a commenter notes "Refresh tokens are one-time use". If our app refreshes, Claude Code's stored refresh token is invalidated, and the owner may be signed out of the official client. If our app never refreshes, it works only while Claude Code has recently refreshed the token. | Mechanism plausible, partly community-sourced. Not tested by design. |
| Security | The token grants inference on the subscription, not just usage reads. Holding it turns the widget into a credential target and contradicts owner Q6 ("do not read credentials") and the SECURITY.md trust boundary. | Design fact |
| Quota or charges | A usage read is not inference, and no report claims it consumes quota or costs money. Anthropic has not documented this. | Likely none. Unverified. |
| Independent while VS Code is closed? | Only until the current access token expires, unless the widget refreshes tokens (see above). In practice it is **not independent** without taking over token management, which is the most problematic behavior. When it works, the data is account-wide: the same `five_hour`/`seven_day` utilization and `resets_at` as the client cache. | Analysis |
| Open-source users | e.g. [wakamex/ccusage](https://github.com/wakamex/ccusage), [duanestorey/claude-monitor](https://github.com/duanestorey/claude-monitor), [anistark/claudemon](https://github.com/anistark/claudemon), [LightspeedDMS/claude-usage](https://github.com/LightspeedDMS/claude-usage), [MOHAMMED-NASSER22/Claude-code-Monitor](https://github.com/MOHAMMED-NASSER22/Claude-code-Monitor). A proposal appears in [Claude-Code-Usage-Monitor #202](https://github.com/Maciek-roboblog/Claude-Code-Usage-Monitor/issues/202). These typically read the credentials file and poll at intervals of 5 min or more. Widespread use does not establish permission. | Projects found. Implementations not audited. |

## Fallback architecture (for discussion, not adopted)

| Tier | Source | Status | Freshness | Identity and time |
|---|---|---|---|---|
| 1 | Status line receiver | Documented. Terminal CLI only. Not invoked in the VS Code panel (I-000). | Live during terminal use | Neither (Trusted mode) |
| 2 | Official client cache `cachedUsageUtilization` | Unofficial, read-only, no credentials. Pending owner Q7. | Hours to days. Refreshes on the client's schedule. | `accountUuid` and `fetchedAtMs` |
| 3 | OAuth usage endpoint | **Not adopted.** Slot reserved for a future *official* interface (documented API, scope, CLI command or written permission). | Would be on demand | Account level |

Selection rule if several are available: prefer the freshest observation with the strongest identity. Never mix sources across a binding change. Label each value with its source ("status line", "Claude app cache · unofficial", "official API") and its age.

## What would change this recommendation

- Anthropic documents a usage endpoint or scope for monitoring, a `claude usage --json`-style command, or a usage field in an officially supported local channel.
- Written confirmation from Anthropic support that personal read-only use of the endpoint with one's own token is permitted, and guidance on refresh and rate limits.

Then design an opt-in adapter that never refreshes or rotates tokens itself, polls at most every 10–15 minutes with backoff that respects 429 responses, and keeps the token only in memory.

## Sources consulted 2026-12-12

[Legal and compliance](https://code.claude.com/docs/en/legal-and-compliance) · [Authentication](https://code.claude.com/docs/en/authentication) · [Issue #31021](https://github.com/anthropics/claude-code/issues/31021) · open-source projects listed above · press coverage of Anthropic's 2026 third-party OAuth enforcement, e.g. [WinBuzzer](https://winbuzzer.com/2026/02/19/anthropic-bans-claude-subscription-oauth-in-third-party-apps-xcxwbn/) and [GIGAZINE](https://gigazine.net/gsc_news/en/20260220-anthropic-third-party-block/). Press items are secondary.
