# Independent evidence audit: current-source callback-family capture

**Result: pass; no evidence blocker found.** Read-only audit of the native Hyprland Wayland capture based on current source commit `58e1150d9ac2466d7d55eda1bb521100135556ed`.

- The evidence SHA manifest verifies. Diagnostic patch and binary hashes match the capture and port reports.
- There are 16 measured logs: four runs in each condition/size cell, plus two separate warmups. Every client record shows the requested exact size and native Wayland (`xwayland=false`).
- Instrumented run 02 at 1256×756 is accurately retained as a valid 59-sample record; all its samples are available and its family-sum closure residual is zero. It is included in the 239-sample cell total.
- Every CSV row matches the raw log. Aggregated sample, dropped, unavailable, invocation, closure, and timing values in `summary.json` were independently recomputed from the logs and match.
- Control callback-family data is unavailable by design because the diagnostic gate is off; its unavailable count tracks frames and does not indicate missing control runs.
- Local links resolve. Before/after snapshots match for active client/workspace, monitor, active window, cursor, and Hyprland config hashes; the desktop was restored to workspace 1 with Ghostty active.

The report treats four-run comparisons as descriptive, does not infer causal instrumentation overhead or an optimization target, and distinguishes CPU wall time from GPU execution and compositor presentation timing. See the [capture report](report.md).
