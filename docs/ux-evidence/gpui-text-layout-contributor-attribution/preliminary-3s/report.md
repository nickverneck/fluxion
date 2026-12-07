# Excluded preliminary 3 s attempts

These runs are preserved to document the failed initial protocol. They are excluded from all comparisons and conclusions because the predeclared minimum is 59 instrumented root-prepaint samples per run.

The 1000×700 warmup and four control/four instrumented runs completed with the 3 s binary. At 1256×756, the warmup and control run 01 completed, but two successive instrumented run 01 attempts each returned 58 samples. Both had 0 dropped/unavailable samples and 0 Text attribution closure mismatches, but were below the acceptance threshold and were not accepted. The unchanged retry also returned 58, so the capture window was extended to 4 s and the entire matched cohort will be recaptured under a single new binary.

The runner closed each Workbench window and returned to workspace 1 in its `finally` path. The before/after restoration checks after the two rejected attempts passed for workspace, active Ghostty client, client set, monitor state, and Hyprland config SHA-256. Raw logs, client metadata, per-attempt summaries, and the 3 s runner are retained in this directory; `SHA256SUMS` covers each file.
