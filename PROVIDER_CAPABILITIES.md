# Subscription monitoring feasibility

## Gemini through Antigravity · 2026-12-17 (I-016)

| Item | Finding |
|---|---|
| Source | `agy usage --output-format json`, Antigravity CLI 1.5.22+. Local command: no agent turn, no prompt. Tested with 1.6.0, managed by the Antigravity VS Code extension at `%USERPROFILE%\.gemini\bin\agy.exe`. |
| Windows | Remaining fraction and reset time per bucket, grouped by model group. Observed: one group "Gemini Models" with one weekly bucket. Five-hour buckets are documented but not observed. |
| Missing | Account id, observation time and plan. The widget shows when it checked (never Live) and cannot detect an account switch. |
| Cost per check | About 2.3–2.7 s, about 181–192 MB peak, about 14 KB of CLI logs (rotated by the CLI). No tokens or turns (verified on every reply). |
| Safety | Google LLC signature, version gate, isolated launch and a pause on unsafe replies ([results](project/reviews/2026-12-17-I-016-results.md)). |
| Excluded | Gemini CLI's private `retrieveUserQuota` endpoint and any token or credential files ([feasibility](project/reviews/2026-12-17-gemini-feasibility.md)). |

## Claude on Windows · 2026-12-13

[Anthropic's usage guide](https://support.claude.com/en/articles/11647753-how-do-usage-and-length-limits-work) describes shared subscription limits across Desktop, web and Code. That establishes what the ring represents. It does not guarantee a common local usage feed. This update supersedes the earlier assumption that an ordinary response always refreshes the cache.

| Windows setup | Reading | Manual and scheduled refresh |
|---|---|---|
| VS Code or Insiders x64 | Local client cache observed | Preview invokes the extension's native executable. Tested locally with 2.1.346. |
| Desktop Chat only | Test Settings → Usage for a dated cache update on a clean profile. No verified export. | No documented background command found. |
| Desktop local Code tab | [Desktop shares local configuration](https://code.claude.com/docs/en/desktop#shared-configuration). Test usage updates separately from Chat. | [Desktop runs interactively](https://code.claude.com/docs/en/desktop#cli-flag-equivalents). A Code tab does not imply a [standalone CLI install](https://code.claude.com/docs/en/desktop-quickstart). |
| Standalone native CLI, alone or alongside Desktop | Test the [built-in usage command](https://code.claude.com/docs/en/commands) against the default Windows profile and compare with the same account's Usage page. | Candidate for both modes. [Non-interactive support varies by command](https://code.claude.com/docs/en/headless). Verify each supported build runs the local command without model inference before enabling automation. |

In v0.1.0-preview through v0.3.0 the cache reader can work without the extension. The refresh launcher only searches extension folders. Desktop-only parity is unverified. A companion CLI would require separate installation and sign-in. No credentials or private endpoints are authorized.

## Original feasibility review

Astra · 2026-12-12 · P-002 · Documentation review only. No accounts, credentials, CLI sessions or private endpoints inspected. Evidence below covers documented surfaces. The proposed Windows integrations have no live validation yet.

> **P-006 revision · Claude draft for Astra review · 2026-12-12.** Applies the [owner responses](DECISIONS.md) to the [P-004a review](project/reviews/2026-12-12-P-004a-claude-review.md). Changes: Claude cycle semantics are now evidence-conditional rather than assumed rolling; Trusted Single Account Mode is the default; plan-label precedence; status-line coverage per environment; Codex launcher resolution and schema pinning. Re-verified against official pages on 2026-12-12. Live evidence comes from [I-000](IMPLEMENTATION_PLAN.md).

## Decision for review

**Conditional go for design. Independent, continuously fresh readings from both providers remain unproven.** Codex has a documented read path. Claude Code can contribute observations during ordinary use on supported plans. A closed or idle session can leave Claude data indefinitely stale. Owner accepted passive Claude reporting with visible age and explicit gaps, subject to verification on 2026-12-12. Never substitute inference, scraping or replayed credentials.

## Capability matrix

| Concern | Codex signed in with ChatGPT | Claude Code signed in with Claude |
|---|---|---|
| Documented machine surface | [App Server](https://learn.chatgpt.com/docs/app-server) over local stdio. Account and limit reads, optional update notifications. | [Status line](https://code.claude.com/docs/en/statusline) receives JSON on stdin. Subscription windows can appear after the first API response. A clock tick can repeat old values. |
| Plan | Account type and planType when supplied. Bucket plan may also appear. On disagreement recheck binding, withhold disputed labels. | [CLI reference](https://code.claude.com/docs/en/cli-reference) documents auth status JSON and authMethod. Login method alone cannot establish tier. No documented tier field. Precedence per owner Q4: documented field → undocumented field from the official client's own output, read without credential access and labeled *unofficial* → manual selection → Unknown Plan. |
| Quota scope | [Pricing and limits](https://chatgpt.com/codex/pricing/) describes shared local and cloud usage, potential weekly limits and flexible credit arrangements. Show **provider quota** for the selected bucket. Verify exact account, seat or workspace scope separately. | [Plan guidance](https://support.claude.com/en/articles/11145838-use-claude-code-with-your-pro-max-or-ultra-plan) describes shared Claude and Claude Code limits. Local delivery of a shared limit is a snapshot. It does not prove a complete feed across devices or model pools. |
| Values and reset | Prefer rateLimitsByLimitId. Use legacy rateLimits only when the map is absent. Keep limitId and primary/secondary slot, usedPercent, windowDurationMins, resetsAt in Unix seconds. Optional credits are separate. | rate_limits.five_hour and seven_day each have used_percentage and resets_at in Unix seconds. Either may be missing or drop at expiry. The [status-line page](https://code.claude.com/docs/en/statusline) calls five_hour "rolling". The [usage-limits article](https://support.claude.com/en/articles/11647753-how-do-usage-and-length-limits-work) says the period starts at the first message and resets in full five hours later, and the weekly limit resets at a fixed time assigned to the account. I-000 resolves the conflict empirically (stable resets_at within a window means fixed). Gateway spend_limit is separate from subscriber quota. |
| Cadence | On-demand read candidate. No safe numeric polling allowance or cross-process push guarantee established in the cited protocol. Observe actual throttling and side effects. | No documented independent subscriber pull located in CLI reference. [Interactive /usage](https://code.claude.com/docs/en/commands) is a manual comparison. A script refreshInterval reruns display logic, with no documented guarantee of new quota. |
| Environment coverage | Native Windows CLI or VS Code extension bundled binary. Resolve the native executable behind any npm or Node launcher. Re-resolve on version change with a visible notice. WSL, SSH and remote containers are out of scope. | Status line is documented for the terminal UI. The VS Code panel does not render it, and whether it executes it is unconfirmed (I-000 check 1). Claude Desktop and claude.ai never invoke it, so their usage appears only at the next Claude Code response. WSL and remote sessions run their own config and cannot reach the local pipe. Separate config directories can mean separate accounts. |
| Missing cases | Signed out, wrong auth, older server, unknown plan, credit-only, empty map, arbitrary models or durations. Never force a dual limit. | Status line documents Pro, Max and Ultra subscription fields. Verified Ultra may only have weekly limits. Additional model limits may exist without corresponding fields. Team and Enterprise interactive visibility does not establish status-line coverage. |
| Out of scope | API key, external token handling, Bedrock and organization billing integrations. No use of credit consumption RPCs. | API and gateway spend, organization [Rate Limits API](https://platform.claude.com/docs/en/manage-claude/rate-limits-api), OAuth reuse and third-party login. Respect [Anthropic credential policy](https://code.claude.com/docs/en/legal-and-compliance). |

Sources above and below consulted 2026-12-12. Record the exact installed client versions, OS build, tier class and evidence date when qualifying a release. Revisit changing plans against [OpenAI plan guidance](https://help.openai.com/en/articles/11369540-using-codex-with-your-chatgpt-plan) and [Claude metering](https://support.claude.com/en/articles/14552983-models-usage-and-limits-in-claude-code). Both ecosystems document Windows workflows ([OpenAI](https://learn.chatgpt.com/docs/windows/windows-sandbox), [Anthropic](https://code.claude.com/docs/en/setup)). Validate native executables first. No WSL filesystem traversal, credential sharing or cross-OS aggregation.

## Proposed read paths and limits of trust

1. **Codex** — explicit connection to a trusted installed CLI in a neutral directory. Start codex app-server with default stdio, initialize and await acknowledgement, send initialized, then account/read with refreshToken false. Require the supported managed ChatGPT context. Read account/rateLimits/read once, validate context again where necessary and close cleanly. Never start threads or turns. Notifications are invalidation hints. Client-managed network, refresh, startup activity and helper costs must be measured. A forced refresh flag of false does not guarantee zero credential activity.
2. **Claude** — offer instructions for a user-enabled local status-line receiver. The receiver is a tiny native executable: it forwards an allowlisted subset (window percentages, resets_at, session_id, receipt time), drops transcript_path and cwd, prints a line immediately, never blocks Claude Code and exits within milliseconds. A PowerShell receiver is not acceptable. Preserve existing status output and settings. Do not install over an existing command or execute arbitrary command text. If coexistence is unsafe, explain the conflict and leave disabled. Forward only allowed windows through protected local IPC. No timer, transcript access, raw JSON file or request from the widget. A manual refresh can only check connection and explain how to inspect /usage. Optional auth status checks are for explicit connection diagnostics, never periodic account polling.
3. **Binding** — select one provider context per Windows user. Use verified stable identity plus workspace context when available, reduced to a local pseudonymous key. Email alone cannot distinguish workspaces. Status-line data does not document account identity. Codex uses its verified identity. Claude has two owner-approved modes:
   - **Trusted Single Account (default).** At connection the user confirms the single Claude account. The widget records the official client's authMethod and configDirectory (from `claude auth status`, without credential access). Observations are attributed to that binding. History records value changes. Alerts use observations received within a short recency window of a status-line event (proposed 120 s). A changed configDirectory or authMethod, a sign-out, an unexpected plan or limit-set change, or a user action ends the binding and starts a new history segment. Ambiguity pauses attribution until the user confirms. The popup states the limit plainly: "Claude identity is assumed from your connection; usage elsewhere appears after your next Claude Code response."
   - **Strict.** The earlier rule: display-only, session-scoped, no history or alerts.
4. **Time** — neither a duration nor a reset alone proves a fixed cycle. Initially suppress elapsed markers and pace on unverified windows. Validate semantics per source, version and limit type. For Claude, if I-000 and later observations confirm resets_at stays constant within a window, treat start = resets_at − duration as a *derived fixed cycle* (owner Q3) and re-check on every observation. Any drift downgrades that window to rolling or unknown. Do not infer a fresh snapshot from a repeated status-line invocation. Show Unknown plan unless reliable metadata exists. Optional manual labels remain visibly manual and cannot create limits.

## Qualification gate before production

After owner plan approval only, run bounded non-production checks using synthetic inputs first. Real checks require authorized clients and ordinary existing activity. Never ask for account secrets or submit prompts for a test. Store only sanitized pass/fail observations and numeric overhead.

| Check | Required evidence | Failure action |
|---|---|---|
| F1 · Windows and cost | Native versions, signed-in and logged-out paths, no model calls, no unexpected helpers, no account mutations and no configuration overwrites. Compare cold start, bounded read and shutdown. | Disable unsafe launch path. Record missing prerequisite. |
| F2 · Signal parity | Compare matching bucket, reset instant and percentage with the provider's own usage view twice, including after independent ordinary usage when available. Allow display rounding only. Confirm semantics before labeling account-wide or fixed. | Keep scope unknown, withhold unreliable metrics or block adapter. |
| F3 · Identity and age | Switch account and workspace, overlap sessions, replay unchanged snapshots, close CLI, cross reset, resume offline. Demonstrate isolation and truthful freshness. | Enforce session-only restrictions or block. Never mix accounts. |
| F4 · Resilience | Missing windows, auth expiry, conflicting labels, slow responses, throttle, cancellation and disconnect. No retries against explicit denials or unnecessary polling. | Pause affected adapter, preserve labeled last success within its binding. |
| F5 · Viability | Check helper cost against [budgets](PERFORMANCE_BENCHMARKS.md), review privacy and owner acceptance of limitations. | Replan before production. No implied waiver. |

Cover Plus/Pro and Claude Pro/Max as initial test candidates where accessible. Simulate free/Go, flexible credits, managed seats, Ultra weekly-only, missing tier and unsupported authentication with synthetic data. A fixture does not qualify a real tier. Publish coverage only for observed combinations. If live evidence is unavailable, mark that combination unverified.

## P-007 · Source matrix (owner decisions Q7, Q9, Q10 of 2026-12-12)

| Source | Provider | Documented | Credentials touched | Freshness | Identity / observation time | Status |
|---|---|---|---|---|---|---|
| Status line receiver | Claude | Yes (terminal CLI only) | None | Live while the terminal CLI is used | None / receipt time | Additional source where available. Not invoked in the VS Code panel (I-000) |
| Client cache `cachedUsageUtilization` | Claude | No (internal) | None | Hours to days. Refreshed by the official client | `accountUuid` / `fetchedAtMs` | **Primary Claude source for V1.0 (Q7).** Event-driven file monitoring. Refresh behavior is under investigation (I-000b) |
| `api/oauth/usage` | Claude | No | Reads the OAuth bearer token | On demand, but rate-limited even at long intervals per [#31021](https://github.com/anthropics/claude-code/issues/31021) and onWatch's "~5 requests per token" note | Account / response time | **Disabled (Q9).** Slot kept for the future. No endpoint or authentication code |
| App-server `account/rateLimits/read` | Codex | Yes | None (the official client authenticates) | On demand, about 0.8 s (I-000) | `accountId`, `userId` / read time | Approved design |
| App-server `account/rateLimits/updated` | Codex | Yes | None | Push, while a session is open | Same session | Cross-process coverage unverified (I-002) |
| `chatgpt.com/backend-api/wham/usage` (used by onWatch) | Codex | No | Reads and rotates `auth.json` | On demand | Account | **Rejected** |

Authorization investigation result (2026-12-12): no documented endpoint, scope, command or permission exists for C1. The paths to authorization are an Anthropic support request for written permission, or a feature request for a documented usage interface. See the [assessment](project/reviews/2026-12-12-oauth-usage-endpoint.md).
