# Performance requirements — v0.5

Owner priority: minimize resource impact while gaming, training models and coding. V1.0 is a widget, not a web dashboard.

## Proposed targets (not measured or owner-approved)
- Total process-tree idle working set below 50 MB preferred; report private bytes and shared working set separately; include helper processes.
- Idle CPU below 0.5% average of total machine CPU; near-zero idle GPU activity.
- No constant animation/render loop or continuous screen capture. Event-driven painting and infrequent timer updates.
- Smooth, brief visible transitions are an owner requirement. Measure first response, frame pacing, completion and return to idle separately. No recurring animation work while idle or hidden.
- Adaptive polling, backoff, no paid inference, avoid resident browser if feasible. Batch writes, compact local history, no silent deletion.
- Required automatic and manual low-resource mode: slower polling, reduced visual effects and no unnecessary repainting; preserve freshness labels.

## Planner deliverables
Compare native Windows and desktop web-shell alternatives; justify tradeoffs including glass composition, accessibility, packaging and memory. Benchmark total process tree in idle, active polling, hover, drag, sleep/resume, fullscreen game and training workload. Record hardware, OS, duration, sample intervals, RAM/CPU/GPU/network and disk metrics; compare workload baseline and widget-enabled runs. Report peak and average values; do not claim results before tests. Establish achievable release gates and document exceptions.

Automatic fullscreen game detection must hide the widget and suppress notifications while monitoring continues. Automatic and manual low-resource controls are confirmed; planner must propose trigger hysteresis, override precedence, recovery, and tests without introducing expensive continuous workload detection.
