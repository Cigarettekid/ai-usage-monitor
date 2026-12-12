# onWatch source review

2026-12-12 · Claude Opus · Reviewed [onllm-dev/onWatch](https://github.com/onllm-dev/onWatch) at `c74475b` (v2.15.1, last commit 2026-12-08, 706 commits) and the commit [`0ab1009`](https://github.com/onllm-dev/onWatch/commit/0ab1009) the owner flagged. Read-only source inspection of a shallow clone kept in a temporary scratch directory outside the repository. Nothing was built or executed, and no onWatch code was copied into this project. GPL-3.0, see §9.

## Verdict

onWatch is a mature, well-tested Go daemon covering about 20 providers, with good engineering hygiene in its storage and failure states. **Its Claude and Codex collection depends on mechanisms we have ruled out:**

- reading and rotating the provider's OAuth credentials;
- writing them back into the provider's credential files;
- impersonating the official clients;
- calling private backend endpoints;
- optionally sending model requests ("quota starters").

**Do not adopt its architecture or code.** Several patterns are worth reimplementing clean-room (§10). It does not simplify our native widget: it is a daemon plus local web server plus WebView2 tray, the opposite of V1.0's design.

## 1. Architecture and provider abstraction

- `cmd/onwatch` runs a daemon (under a supervisor, plus a Windows Task Scheduler entry). It hosts one **agent per provider** (`internal/agent/*_agent.go`, each running its own `time.Ticker` loop) and per-provider stores (`internal/store/*_store.go`) on one SQLite database. A tracker (`internal/tracker`) derives cycles and insights. `internal/web` serves an HTTP dashboard and JSON API.
- UI surfaces are **clients of the local HTTP API**: a tray/menubar companion process (a frameless WebView2 window on Windows), a VS Code extension and a GNOME extension.
- The abstraction is per-provider agent plus store with shared poll-status reporting (`poll_status.go`), not a narrow adapter interface. Every provider has its own loop, so providers are naturally independent. That property is good, and we should keep it (§10).

## 2. Claude and Codex collection

| | Claude (`anthropic_*`) | Codex (`codex_*`) |
|---|---|---|
| Primary data | `GET https://api.anthropic.com/api/oauth/usage` with the bearer token read from `~/.claude/.credentials.json` (Keychain/keyring on Unix). Headers `anthropic-beta: oauth-2025-04-20` and **`User-Agent: claude-code/2.1.289`**. | `GET https://chatgpt.com/backend-api/wham/usage`, a private backend, with the bearer token read from `~/.codex/auth.json`. Not the documented app-server. |
| Token refresh | `POST https://platform.claude.com/v1/oauth/token` with **Claude Code's own OAuth client ID** and `User-Agent: claude-cli/<ver> (external, cli)`. The rotated pair is **written back** into Claude Code's `.credentials.json` (a `.bak` copy of the old tokens is left beside it). | Same pattern with the Codex CLI client ID, written back into `auth.json` (plus `auth.json.bak`). |
| Secondary | Status-line "bridge". onWatch **edits the user's `settings.json`**, prepending a bash snippet that saves the **entire** stdin JSON (including `transcript_path` and `cwd`) to `~/.onwatch/data/anthropic-statusline.json`. A fresh file (under 5 min old) is used instead of the API. The full API poll then runs only every N cycles (default 10). | none |
| Account handling | Detects `/login` switches in `~/.claude` and keeps per-account history (`anthropic_accounts`). | Profiles from `CODEX_HOME` and OpenCode stores. |
| Quota spending | Optional "auto quota-starter" runs `claude -p --model haiku … "Reply with only these two words"` to start a 5-hour window: a **model request**. | Same idea for Codex. |

## 3. Scheduling and configurable intervals

- Each agent runs a fixed `interval` ticker set from configuration (one global poll interval in `.env`/settings). Claude adds the "API poll every N cycles" hybrid when the bridge is fresh.
- There is no per-provider adaptive cadence (active/idle), no jitter on the ticker, and no catch-up suppression beyond the ticker semantics.

## 4. HTTP 429 handling

- The usage client maps 429 to `ErrAnthropicRateLimited`, but **does not read `Retry-After` for the usage endpoint**. It does parse it for the token endpoint.
- **On a usage 429, the agent refreshes the OAuth token to obtain a new access token with a fresh rate-limit window.** The commit `0ab1009` message says "bypass Anthropic rate limits via OAuth token refresh" and claims "~5 requests per token". The current code keeps this path, with a comment citing issue #31021.
- Guards added since then:
  - Exponential backoff for *token-endpoint* 429s: 5 min doubling to a 6 h cap, decayed by one step when a backoff expires, **without jitter**.
  - A `refreshGuard`, plus a check whether Claude Code is running, so a refresh token the official CLI is about to use is not spent.
  - A preference for a newer token found on disk.
  - Escalating backoff when a refreshed pair cannot be saved.
  - An auth-paused state with bounded recovery from 15 min to 6 h.
- **The many guards show the core problem:** rotating a one-time refresh token shared with the official client is inherently racy.

## 5. Credential-management risks (why we must not copy this)

1. **Policy:** this collects, uses, rotates and stores Claude.ai and ChatGPT credentials in a third-party app, and presents the official clients' identifiers. Anthropic's [legal and compliance page](https://code.claude.com/docs/en/legal-and-compliance) states developers "may not collect, store, or intermediate Claude.ai credentials or session tokens".
2. **Concurrent sessions and invalidation:** refresh tokens are single-use. If onWatch and Claude Code (or two Claude Code sessions, or the VS Code extension) refresh around the same time, one holds a consumed token and gets `invalid_grant`. The user is then signed out. Detecting whether Claude Code is running narrows that window but cannot close it: the extension and CLI may refresh at any moment.
3. **Lost updates:** the Windows write-back is an unlocked read-modify-write of `.credentials.json` followed by a rename. A concurrent write by the official client can be overwritten, losing a just-rotated token.
4. **Credential sprawl:** `.credentials.json.bak` and `auth.json.bak` duplicate secrets on disk, outside the owner's control.
5. **Rate-limit circumvention:** obtaining fresh tokens to escape a 429 deliberately evades the provider's limit. The owner has prohibited this.
6. **Privacy:** the status-line bridge persists the full payload, including transcript path and working directory.
7. **Settings mutation:** onWatch rewrites the user's Claude `settings.json` and re-verifies it periodically.

## 6. Storage (SQLite)

- `modernc.org/sqlite` (pure Go, no cgo). WAL, `synchronous=NORMAL`, `cache_size=-500` (about 500 KB), `foreign_keys`, `busy_timeout=5000`, one or two connections.
- Claude tables: `anthropic_snapshots` (`captured_at`, **`raw_json`**, `account_id`), `anthropic_quota_values` (name, utilization, `resets_at`), and **`anthropic_reset_cycles`** (`cycle_start`, `cycle_end`, `resets_at`, `peak_utilization`, `total_delta`). It also has `window_cycle_repair.go`, migrations and batching.
- Dedupe: statusline samples are deduped by file mtime, and `olderThanStored` prevents regressions to an older sample. Retention pruning exists for some providers. It keeps the latest values per source.
- **For us:** adopt the cycle table and the "never store an older sample" rule. Do not store raw JSON: our allowlist and privacy rules forbid it.

## 7. How it gets its low RAM

- Go runtime tuning: `debug.SetMemoryLimit(40 MiB)`, `SetGCPercent(50)` and periodic `debug.FreeOSMemory()`. A small SQLite cache, a single static binary with embedded assets, and no UI inside the daemon.
- **The README figure (~34 MB idle) is the daemon only.** On Windows the tray is a separate process hosting WebView2, which adds Edge renderer and GPU processes, typically far more than the daemon. This is not comparable to our whole-tree budget.
- A native Rust process has no GC heap to tune. Our levers are no WebView, a small SQLite cache, short-lived helpers and freeing render resources when hidden.

## 8. Windows

- Ships amd64/arm64 binaries and a PowerShell installer. Auto-start uses `schtasks` with an XML logon task under a supervisor. The credential path is `%USERPROFILE%\.claude\.credentials.json`.
- The status-line snippet handles Git Bash `HOME` differences by embedding an absolute forward-slash path. This is a useful detail we confirmed independently.
- The tray uses `fyne.io/systray` plus `go-webview2`. The repository also depends on `steipete/sweetcookie` for browser-cookie reading (other providers). Browser-cookie extraction is out of bounds for us.

## 9. GPL-3.0 implications (not legal advice)

- Studying the code and reimplementing *ideas* in our own words is fine. Copying or translating code (including constants such as client IDs, the bridge snippet or the SQL schema verbatim) into our project would make our distributed binary a derivative work under GPL-3.0. We would then have to release our source under GPL-3.0.
- Running onWatch as a separate program that our widget talks to over HTTP is usually treated as aggregation. But it would import all the credential risks above, plus a web server, contrary to V1.0.
- **Rule for this project:** no onWatch code, snippets or constants in our repository. Cite design ideas in review records only. The project's own license (P07) is still open.

## 10. Patterns worth reimplementing (clean-room)

| Pattern | onWatch evidence | Our form |
|---|---|---|
| Independent per-provider loop | one agent per provider | One scheduler task and state machine per provider (P-007 proposal) |
| Distinct poll outcomes | `poll_status.go` with a *source stale* outcome separate from failure | Connection state enum: Live, Cached, Stale, Rate-limited, Auth paused, Offline, Unsupported |
| Never regress to older data | `olderThanStored` | The reconciliation rule already exists. Add a test. |
| Dedupe by source mtime | statusline mtime | Dedupe the client cache by `fetchedAtMs` |
| Reset-cycle table with peak and delta | `anthropic_reset_cycles` | A compact cycle summary for future history and charts |
| Bounded escalating recovery for auth pauses | 15 min → 6 h | Use this for Codex auth errors, but recover on a file or identity change event, not a timer |
| Login-switch detection | `syncDefaultLogin` | Our binding segmentation (Q2) |
| Small DB cache, WAL, single writer | pragmas | Match our SECURITY plan, but keep rollback journal or WAL as decided |

**Reject:** token refresh or rotation, write-back, `.bak` secrets, client-ID reuse, User-Agent impersonation, private Codex backend, settings auto-edit, raw payload persistence, quota starters, cookie extraction, local web server and WebView2 tray.
