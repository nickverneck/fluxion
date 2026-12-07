# Draw-phase Wayland evidence review

**Result: Pass.** Independent artifact review found no blocking mismatch in the six captures, aggregate calculations, screenshots, or cleanup claims.

## Checks performed

- Reparsed all six raw GPUI summary lines. For every run, the request-layout, prepaint, and paint sample counts each equal both `gpui_draw_journal_events` and the `gpui_window_draw_wall_time` histogram count. No run reports journal loss or phase-sample overflow. All six classify zero frames on time against 16.667 ms.
- Recomputed each size's draw totals and phase means from the per-run summaries. The results match `raw/aggregate.json` and the report: 1000×700 has 200 draws and phase means 3.700/26.166/11.825 ms; 1256×756 has 191 draws and phase means 3.832/26.529/13.170 ms. The report correctly describes its p50/p95 table entries as averages of the three per-run quantiles, not pooled frame quantiles. The stated phase-sum remainders also match the inputs to rounding.
- Checked all six metadata files. Each records the requested and actual client size, a native Wayland surface, HDMI-A-1 at 1920×1080/60 Hz and scale 1, complete uncapped journal data, and a three-second static CPU observation. The raw 1000×700 run-1 artifact uses earlier field names (`client`, `monitor`, `static_cpu_sample_seconds`, `static_cpu_ticks_*`, and `clk_tck`); runs 2–6 use `client_at_summary`, `monitor_after_capture`, `static_observation_seconds`, and `process_cpu_ticks_*`. The schema differs, but normalized values are consistent and do not change any report claim. `getconf CLK_TCK` independently returns 100; each idle observation is zero or one tick (0–0.01 CPU seconds, at most about 0.33% of one core over three seconds).
- Ran `sha256sum -c docs/ux-evidence/workbench-draw-phase-wayland-critic/checksums.sha256`; every listed log, metadata file, aggregate, and screenshot passed. The three measurement screenshots at each size are byte-identical, consistent with the fixed scene.
- Visually inspected the initial and restored walkthrough captures at both sizes. The Battery selection, scene, no-result state, and Ready status are visible before and after. Independent pixel comparison of the viewport crops found zero changed pixels at either size (1000×700 crop 602×480; 1256×756 crop 712×536). The selection and scroll changes shown in intermediate captures are view interactions; the report says no simulation was run or project saved.
- Verified cleanup independently: `/home/nick/.config/hypr/hyprland.lua` has SHA-256 `03328c834226cb329247a64d69f87656842162c9dfc17ef3136a845e77ae7fad`, matching the report's backup hash; HDMI-A-1 is restored to 3840×2160/30 Hz at scale 1, workspace 1 is active, Ghostty has focus, and no Workbench process remains.

## Limits

These are instrumented debug-build CPU phase timings from a synthetic Hyprland session. They do not measure delivered FPS, compositor presentation timestamps, GPU execution, or the isolated `gpu_canvas` callback. The static CPU observations are process-level and quantized to 10 ms ticks. The brief UI walkthrough uses synthetic pointer input and does not establish physical input behavior or screen-reader output.

The metadata key difference in the first run is nonblocking, but future captures should use one normalized schema. No source, metadata, or critic report files were changed during this review.
