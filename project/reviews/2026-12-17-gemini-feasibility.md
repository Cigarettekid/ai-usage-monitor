# P-008 · Gemini as a third provider: feasibility

Claude · 2026-12-17 · Documentation and web research only. No Google account, CLI or endpoint was used. Most sources are Google's own pages, the official Antigravity CLI changelog and reference, and Gemini CLI GitHub discussions. Some details come from third-party guides and are marked as such.

## Short answer

"Gemini" is three products with three different quota systems. Which one the owner uses decides whether Gemini behaves like Codex (good) or worse than Claude.

| Product (consumer plans: free, AI Plus, AI Pro, AI Ultra) | Quota shape | How a widget could read it | Fit |
|---|---|---|---|
| **Antigravity** (IDE and `agy` CLI) | Five-hour and weekly limits per model group, shown as remaining percent with reset time | `agy usage --output-format json` (CLI 1.5.22+, December 2026): an official command that prints quota **without starting an agent turn or spending quota** | **Like Codex.** Official, local, read-only, structured |
| **Gemini app** (gemini.google.com, mobile) | Compute-based: refreshes every 5 hours up to a weekly limit (since May 2026) | Only the signed-in web page `gemini.google.com/usage`. No local data, no API | **Worse than Claude.** Nothing local to read |
| **Gemini CLI / Gemini Code Assist** | Requests per minute and per day | Consumer accounts **no longer served** since 18 June 2026 (moved to Antigravity CLI). Enterprise and API-key users remain. Remaining quota only via the private `retrieveUserQuota` endpoint with the CLI's OAuth token | **Like the Claude endpoint that Q9 forbids.** Not for consumer plans anyway |

**Recommendation:** treat "Gemini" as **Antigravity quota read through `agy usage`**, the same pattern as the Codex app-server: an official client the user installed, asked for its own quota. Do not scrape the Gemini web page. Do not use private endpoints or OAuth tokens.

## Owner answer and probe results (2026-12-17)

**Owner:** uses the **Antigravity VS Code extension** (`google.google-antigravity` 1.14.0); Gemini Code Assist was uninstalled (its folder `google.geminicodeassist-2.113.0` was still on disk at the time of the probe). So the target is Antigravity, read with its own CLI.

**Probe** (Claude, read-only, this PC): `C:\Users\<user>\.gemini\bin\agy.exe usage --output-format json`, CLI **1.6.0**, the copy the extension manages. Four runs.
- **No model turn:** every run returned `status: SUCCESS`, `num_turns: 0`, all token counts 0 and an empty `conversation_id`. Values were identical across runs. No email or account id in the output.
- **Shape** (one JSON document, 924 bytes):
  - top level: `status`, `num_turns`, `usage{…tokens}`, `response` (the same table as text), `command{name: "usage", data}`;
  - `data.groups[]`: `name`, `description` (lists the models in the group);
  - `groups[].buckets[]`: `id`, `name`, `description`, `window`, `remaining_fraction` (0–1), `reset_time` (UTC, RFC 3339).
- **Observed:** one group, "Gemini Models", one bucket `gemini-weekly`, `window: weekly`. Values omitted. **No five-hour bucket** was returned. Some plans reportedly also get one, and other groups (such as non-Google models) may appear.
- **Cost per call:** about 2.1–2.6 s wall time, about 250 ms CPU, peak working set about **192 MB** (the exe is 322 MB). Comparable to starting the Codex app-server; acceptable only at the user's refresh interval, never on hover.
- **Side effects:** each run writes a new log file (17–34 KB) under `.gemini\antigravity-cli\log\`, updates `cli.log`, `cache/onboarding.json` and one 586-byte `implicit/*.pb`, and creates an empty (0-byte) crash placeholder. Log rotation was not observed over five runs; at a 5-minute interval that could be about 288 log files a day. Must be checked before polling.

**Fit with the widget:** good. One ring per provider with an outer and an inner arc maps to five-hour and weekly when both exist; with weekly only, the outer track shows as "not provided" (never 0%). The quota is shown as *remaining*, so the widget shows used = 1 − remaining. The reset time is explicit, so the elapsed marker can be derived the same way as Codex (window length is "weekly"; the five-hour length is assumed from its name and must be confirmed on a Pro account).

## What is still unknown (verify before planning)

1. ~~**Which product the owner means.**~~ Answered: Antigravity. Kept for context: If the goal is "how much of my Gemini app chat limit is left", there is no supported local source; the widget could only link to `gemini.google.com/usage`.
2. **Whether Antigravity and the Gemini app share one quota.** Google has not said; forum questions are unanswered. Assume they are separate until shown otherwise.
3. **Model groups.** Users report separate pools (for example all Gemini models vs non-Google models such as Claude inside Antigravity). The ring design assumes two windows (five hours and weekly) for one pool. Which pool to show, or how to show several, needs an owner decision after seeing real output.
4. **JSON schema stability.** The CLI is closed source and two months old for this command; a later changelog entry changed how missing remaining values are reported. Pin a qualified version range, as for Codex.
5. **Cost per read.** `agy usage` contacts Google's backend and starts a process each time. Measure CPU, memory and duration, and check whether frequent calls are rate-limited.
6. **Windows behaviour.** Installed via `winget install Google.AntigravityCLI`; the `usage` subcommand has not been seen on Windows yet. It is not available when signed in with a Gemini API key.

## Proposed next step (no product code)

A small owner-assisted probe, like I-000 for Claude and Codex:
1. Owner installs the Antigravity CLI and signs in with their Google account.
2. Owner (or Claude, with approval) runs `agy usage --output-format json` a few times, before and after some Antigravity use, and once after a reset.
3. Record only: CLI version, the field names, the model groups, remaining fractions, reset times and how long the command took. No tokens, account files or prompts.
4. Compare with the Antigravity app's own usage panel.

If that works, write the provider plan (capability matrix row, ring mapping, refresh interval, acceptance cases) for owner approval.

## Sources

- [Gemini CLI discussion: transition to Antigravity CLI](https://github.com/google-gemini/gemini-cli/discussions/27274) and [stopped serving individual accounts](https://github.com/google-gemini/gemini-cli/discussions/28017)
- [Antigravity CLI changelog](https://github.com/google-antigravity/antigravity-cli/blob/main/CHANGELOG.md) and [CLI command reference](https://antigravity.google/docs/cli/reference/)
- [Gemini Apps limits for Google AI subscribers](https://support.google.com/gemini/answer/16275805) and [9to5Google on the new limits](https://9to5google.com/2026/05/28/gemini-new-usage-limits/)
- [Gemini Code Assist quotas](https://developers.google.com/gemini-code-assist/resources/quotas)
- Third-party descriptions of the private quota endpoint: [openusage Gemini provider notes](https://github.com/robinebers/openusage/blob/main/docs/providers/gemini.md), [quota-tray issue #1](https://github.com/christrancoach/quota-tray/issues/1)
- Quota-pool reports (anecdotal): [Google AI developer forum](https://discuss.ai.google.dev/t/the-new-antigravity-usage-model/147117)
