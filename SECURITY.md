# Security, storage and dependencies

Astra · 2026-12-12 · Proposed controls and review checklist. Review before real qualification and again before release. No security testing has been performed.

## Trust boundaries

| Risk | Required control and negative test |
|---|---|
| Login or paid request | User signs in through the provider's client. Never read credential files, cookies, OAuth tokens, environment secrets or private APIs. Allow only documented handshake and account/limit reads. Reject turns, login, logout, reset consumption and server-initiated tool actions. Assert an exact outbound message allowlist against a fake client. |
| Executable substitution or workspace configuration | Resolve the native executable behind npm or Node launchers and record its version. Re-resolve after client updates with a visible notice, never silently. Use a user-confirmed absolute local executable and trusted install location. Check provenance and version. Launch without shell interpolation, in an app-owned neutral directory, with minimal environment and inherited handles. No repository config, elevated permissions or package auto-install. Reject relative paths, scripts and untrusted shims. Check for configured plugins, updates or ancillary traffic indirectly during qualification. If startup runs unrelated actions, stop qualification. |
| Hung or misbehaving helper | Isolate owned subprocesses with a [Windows job object](https://learn.microsoft.com/en-us/windows/win32/procthread/job-objects) where supported. Enforce duration, output and child limits. Drain and discard stderr. Cancel only owned work. Test timeout, rapid relaunch, broken pipe and orphan cleanup. Never terminate a user's running CLI. |
| Status-line interference | User opts in and can remove it. Provide a fixed local receiver, no arbitrary shell chaining. If custom output exists, require safe user-managed composition preserving the previous output or decline setup. Do not silently edit configuration. Verify no disruption if the widget is absent, busy or closed. |
| Local IPC impersonation | Use a per-logon local named pipe, explicit logon SID ACL, first-instance checks, reject remote clients, verify peer session and expected executable, never impersonate. No TCP listener. Bound framing, schema and queue depth. Reject cross-user, stale-generation and spoofed events. Same-user malicious software remains a risk. |
| Untrusted input | Cap status input at 256 KiB and Codex frames at 1 MiB initially. Reject truncation, duplicate keys, deep structures, excessive arrays, invalid units and terminal control characters. Allowlist scalar fields. Drop transcript paths, project names, environment, email, organization details, source and prompts immediately. No raw payload forwarding or persistence. |
| Privacy and attribution | Process account metadata only in memory for binding. Use a random binding ID. Account-change signals (Codex IDs, Claude configDirectory/authMethod) are compared through a locally salted hash. P-006 simplification of the earlier DPAPI-keyed pseudonym, pending Astra review. Claude Trusted mode attributes data to the user-confirmed account and segments history on any change signal. No unsalted email identifiers. If stable identity or freshness cannot be confirmed, withhold durable history and notices. Never infer ownership from the Windows SID alone. |
| Leakage through diagnostics | No telemetry export, crash uploads, clipboard capture, raw command traces or response dumps. Default diagnostics are bounded in-memory status codes and durations. Redact before logging. Test synthetic canaries across errors, DB, settings, IPC, reports and Git. No personal details in notifications. |

The widget makes no direct provider HTTP calls in this proposal. Codex's own client may contact its service. Validate actual destinations and side effects using approved metadata-only observation. Claude input is local and passive. Never relax policy to achieve parity.

### P-007 · Claude usage endpoint controls (future only)

C1 is disabled (Q9), and V1.0 contains no endpoint client or authentication code. These controls bind any future implementation after an authorization record exists. The C2 cache watcher reads only `~/.claude.json` and parses only the allowlisted key. It never opens `.credentials.json`. If C1 is ever enabled:
- read the token read-only at request time, keep it only in memory and zero it after use;
- never refresh, rotate, write, back up or log tokens, and never create `.bak` copies;
- send an honest User-Agent, and no official client ID;
- treat 401/403 as Paused until the credential file changes;
- never escape a 429 by token changes, alternate credentials or cookies;
- redact response bodies, and keep only allowlisted numeric fields.

Rejected after the [onWatch review](project/reviews/2026-12-12-onwatch-review.md): credential write-back, client impersonation, settings auto-edit, raw status-line persistence, quota-starter model requests and browser-cookie extraction. No onWatch (GPL-3.0) code or constants may enter this repository.

## Local retention and failure recovery

- Store under the current user's LocalAppData in an app-private directory with a restrictive ACL. Protect settings and database, including sidecars. Store no provider secrets. Proposed SQLite history is **not encrypted as a whole**. Same-user compromise, device backups and administrators remain risks. Review device encryption needs before deployment.
- Single writer, foreign keys enabled, parameterized statements, versioned schema, bounded busy timeout and explicit transactions. Start with rollback journal mode to simplify sidecar cleanup. Benchmark actual writes. Coalesce verified changes for up to 60 s normally and 5 min in reduced mode. Flush on orderly shutdown or before an alert. Unexpected shutdown may lose only unflushed changes.
- Store connections by random binding ID, window definitions, normalized change points with evidence and UTC, and alert reservations keyed by cycle/rule. Maintain an atomic last-known summary. Append only on meaningful verified change. Collapse exact retries using source version/event identity or canonical values plus observation identity. Repeated values after an intervening change remain meaningful. Do not store every poll or infer zero for gaps.
- Retain history until manual deletion, including after disconnect. Show size, warn on growth or low space and pause writes on failure. For scale, 4 changed windows every 10 min × 365 days × 144 samples/day × 256 bytes ≈ 54 MB/year before indexes and journaling. At 2 min that estimate grows fivefold. Measure actual bytes per row and physical write amplification.
- Confirm provider-specific or all-history deletion. Pause ingestion, invalidate pending generations, clear queued writes, delete associated observations, summaries and alert state in one transaction and clear memory. Use SQLite secure deletion and checkpoint/close any sidecars. Reopen and verify isolation, then seed silently from subsequent new observations. Disclose that logical removal cannot guarantee erasure from backups, SSDs or OS snapshots. Do not create hidden history copies.
- Version migrations must be transactional and reversible or have a tested, user-controlled recovery path. On corruption preserve the original in place, disable writes, explain recovery and require explicit permission for destructive repair. No fallback into a different user's store. Uninstall must offer a deliberate data choice and remove owned startup entries.

## Dependency and release review

| Candidate | Purpose and risk |
|---|---|
| Stable Rust MSVC toolchain, Windows SDK and [windows](https://github.com/microsoft/windows-rs) | Narrow feature list. Isolate unsafe handle, callback and COM code. Audit lifetimes and thread affinity. Test availability of runtime dependencies on clean Windows. |
| serde and serde_json | Typed bounded parsing. Avoid debug formatting raw payloads and retaining arbitrary schema extensions. |
| [rusqlite](https://github.com/rusqlite/rusqlite) with bundled [SQLite](https://sqlite.org/copyright.html) | Reproducible engine choice creates patch responsibility. Disable extension loading. Check engine version, compile flags, native linkage and advisories. |
| Provider clients | External, separately installed and user-controlled. Record supported versions. Do not bundle credentials, CLIs or provider artwork without authorization. |

Before adopting a dependency, justify necessity, pin the toolchain and lockfile, review transitive crates, build scripts, licenses, notices and advisories. Record an inventory and checksums per release. Block unresolved high-risk vulnerabilities and missing rights. Prefer a signed per-user package from an approved channel, no background updater in V1.0. Keep signing credentials outside repository and build logs. Test clean install, startup disablement, upgrade, uninstall and rollback. Distribution and project license remain open.

Security references reviewed 2026-12-12 include [pipe ACLs](https://learn.microsoft.com/en-us/windows/win32/ipc/named-pipe-security-and-access-rights), [local pipe controls](https://learn.microsoft.com/en-us/windows/win32/api/namedpipeapi/nf-namedpipeapi-createnamedpipew), [DPAPI](https://learn.microsoft.com/en-us/windows/win32/api/dpapi/nf-dpapi-cryptprotectdata), [secure deletion limitations](https://sqlite.org/pragma.html#pragma_secure_delete) and the [provider policy links](PROVIDER_CAPABILITIES.md).
