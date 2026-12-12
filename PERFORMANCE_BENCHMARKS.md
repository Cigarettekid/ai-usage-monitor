# Benchmark protocol and candidate release budgets

P-004 · 2026-12-12 · **No results yet.** Targets for owner review, derived from the [performance brief](PERFORMANCE_REQUIREMENTS.md). No application exists to measure. A measurement failure requires investigation or a documented owner exception. Never count an unmeasured case as passed.

## What counts

Measure the widget plus all induced costs. Include installers separately at setup, provider subprocesses, shells, status-line receiver launches, IPC, tray, database, GPU composition and child processes that outlive a sample. For existing provider sessions compare identical runs with the receiver disabled and enabled. Attribute incremental shared-service, DWM, provider and network cost separately. Report inclusive sums as well as adjusted deltas. Never subtract an idle provider process the widget started.

## Candidate gates

Use decimal MB for memory and traffic. CPU is total user + kernel seconds divided by (wall seconds × logical CPU count), expressed as percent of total machine capacity. Sum process working sets conservatively and also report private working set, shared pages and private committed bytes separately. Report GPU engine utilization and dedicated/shared memory. Compare like-for-like workloads.

| Metric | Proposed gate |
|---|---|
| Warm idle, hidden and reduced | Each run averages <50 MB summed working set, <0.5% CPU, <0.1 percentage point incremental GPU activity. Include scheduled reads. Also report between-read residency. |
| Active reads and interaction | Full tree peak ≤150 MB and rolling 10 s CPU ≤3% of machine. No persistent helper after read. First visible popup frame within 100 ms p95 after dwell, pointer-to-paint ≤33 ms p95 during drag. |
| Motion quality | At fixed 60 Hz and an available 120 Hz or higher refresh rate, target p95 presented-frame interval ≤1.5 refresh periods during uninterrupted transitions. Flag gaps over two periods. Reach the final state within the designed duration plus two refresh periods from first frame. Zero recurring animation wakes after settling. |
| Idle disk and network | ≤5 MB physical writes/hour and ≤2 MB attributed traffic/hour in idle test. Separately report reads, write amplification, helper traffic and request count. Zero paid calls, zero independent Claude polls and no idle animation. |
| Fullscreen and training | No visible widget or notices during confirmed fullscreen. Monitoring continues. **Revised (P-006):** gate on deterministic proxies: the window is truly hidden (`SW_HIDE`, not zero opacity), zero widget presents and paints, wakeups per minute under a fixed bound in a WPR trace, and helper cost within the reduced-mode cap. Run one confirmatory game and one training run. Report frame-time and throughput deltas as information, because run-to-run noise often exceeds 1%. |
| Reliability | No orphan process or unbounded queue. After warm-up ≤5 MB private-byte growth over 8 h at comparable quiescent points, stable handle count, no periodic retry storm. Confirm expected historical growth separately. |

The peak ceiling is a hypothesis, especially for Codex startup. If it fails, first identify the contributing process. Lower polling frequency may reduce average cost but cannot fix an excessive peak. Compare supported alternatives or return the integration to review. Never hide cost by excluding a short-lived process.

## Per-milestone resource check (owner Q5)

Low resource use is gated at every milestone, not only in M3. Each merge to dev runs a short scripted check: 10 min warm idle visible, 10 min hidden, one Codex read and one passive burst. Record summed working set, private bytes, CPU, wakeups per minute, paints while hidden and helper peak. Compare with the previous dev baseline. A regression beyond noise, or a breach of the idle gates above, blocks the merge until fixed or until the owner grants an exception. M3 runs the full protocol below.

## Reproducible procedure

1. Record candidate commit, build flags and binary hash, Windows edition/build, DPI and monitor layout, CPU/logical cores, RAM, GPU/driver, storage, network, power profile, client versions, workload versions and settings. Record scope class only, no account names or usage payloads.
2. Use the same machine, thermal starting range, background software, driver, frame cap, workload seed and power conditions. Run paired off/on trials, alternate order and warm caches consistently. At least three pairs per scenario and five for game/training. Include repeated off/off controls. If measurement noise spans the threshold, expand trials or mark inconclusive.
3. Use Windows performance counters at 1 s for steady runs and short 100 ms traces for interactions. Use [Windows Performance Recorder](https://learn.microsoft.com/en-us/windows-hardware/test/wpt/windows-performance-recorder) and WPA for process start/stop, CPU, disk, GPU and wake analysis where available. Verify counter coverage with short helper launches, event totals and process high-water metrics. Capture traffic counts and bytes without payloads. Keep tracing overhead equal on both sides. Use game frame telemetry and training steps/s or samples/s from deterministic local workloads.
4. Separate deterministic fixture replay from real client qualification. Benchmark passive receiver overhead with synthetic input, then normal authorized sessions where available. No paid activity generated for testing. Missing live evidence remains open. Never commit traces, private paths or raw provider data.
5. For every run report mean, peak, p95 and sample count where applicable, process totals and baseline deltas. Gaming regression = 100 × (on p99 frame time / off p99 − 1). Training loss = 100 × (1 − on throughput / off throughput). Report all pairs, median and range, clock/power throttling and outliers. Review worst spikes even if averages pass.

| Scenario | Minimum per run after 5 min warm-up unless specified | Observe alongside common counters |
|---|---|---|
| Cold launch and login | 10 separate launches, no warm-up | Time to first usable icon or setup, startup impact and single instance |
| Idle visible, hidden, reduced | 60 min each, two enrolled sources | Scheduled reads, wakes, stale transitions, unchanged writes, peak helper |
| Active and errors | 30 min normal cadence plus accelerated offline fixtures | Timeout, 429, malformed, missing client, passive bursts, retry and cancellation |
| Hover, pin, drag and window motion | 10 min, 30 interactions of each type per tested refresh rate | Measure first frame, frame intervals and completion separately. Test rapid reversal, settings windows, notices, arc updates, mixed DPI, device loss, all themes, glass fallback and reduced motion. |
| Sleep, resume, clock and network | 5 cycles spanning simulated reset with 2 min observation after each | No catch-up burst, expired data cleared, one eligible recheck |
| Game | One confirmatory 30 min run each for exclusive and borderless, multiple entry/exit events (P-006) | Hidden-state presents, paints and wakeups (gate). Frame-time p50/p95/p99 informational. Suppression latency, restore and notification count. |
| Training | 30 min steady CPU-bound and GPU-bound local jobs, Auto and Force Low | Throughput, VRAM contention, allocation failures and interaction spikes |
| Soak and history | 8 h, plus synthetic multi-year store | Leak slope, handles, DB growth, deletion, migration and low-space behavior |

## Result record

Save a sanitized report per candidate in project/reviews/ with scenario, configuration, hardware, exact commands or trace profile, repetitions, helper attribution, baseline/on summary, peak and mean values for each resource, workload deltas, pass/fail/inconclusive, reviewer, fixes and rerun evidence. Record any signed-off exception with scope, owner, expiry and mitigation. The reference above was reviewed 2026-12-12.
