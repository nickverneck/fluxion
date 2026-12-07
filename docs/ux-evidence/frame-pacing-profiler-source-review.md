# Independent source review: bounded frame-pacing diagnostic

**Review date:** 2026-12-07
**Reviewed:** uncommitted Workbench diagnostic at the current `main` worktree, against the pinned GPUI source and the presentation-timing feasibility review.

## Result

The opt-in profiler path is correctly feature- and debug-gated, bounded, and clearly distinguishes host-side timing from compositor presentation and GPU execution. I found no source-level correctness blocker.

The fixed-scene loop does re-render the viewport on each scheduled callback: `Workbench::render` calls `advance_frame_pacing_diagnostics` and rebuilds `viewport_panel`; that constructs a new `gpu_canvas` whose callback calls `Viewport::draw` and submits the offscreen pass. GPUI's pinned `gpu_canvas` implementation documents that the element tree is rebuilt each frame and consumes the callback once per paint (`bite-gp-authoring-1.25.203/src/elements/gpu_canvas.rs:20-27,270-275`). `Window::request_animation_frame` schedules a notification for the current view (`bite-gp-authoring-1.25.203/src/window.rs:3030-3053`). This gives an input-independent, repeated draw of the unchanged scene without mutating camera, design, selection, or simulation state.

## Verified implementation behavior

- `frame-pacing-profiler` is an opt-in alias for `gpui/profiler`; the ordinary dependency feature set does not enable profiler instrumentation (`prototypes/workbench-ui/Cargo.toml:13-17`).
- `run.sh` only adds that Cargo feature when `ELECTROCAD_FRAME_PACING_DIAGNOSTICS` is `1` or `true` (`prototypes/workbench-ui/run.sh:15-19`). The diagnostic code itself is under both `debug_assertions` and `frame-pacing-profiler`, and checks the same environment variable on the first Workbench render (`prototypes/workbench-ui/src/main.rs:52-77,203-228`).
- One process-local run stops after three seconds or 240 requested redraws, whichever comes first. It requests each next frame through GPUI, then stops requesting and emits one stderr summary (`main.rs:54-57,203-252`). The duration is wall-clock time for this diagnostic only; it does not change simulation time.
- A GPUI histogram baseline is taken at the first diagnostic render. Final histograms subtract that baseline, including per-refresh buckets via `RefreshIntervalFrames::since`, so startup frame samples are excluded (`main.rs:104-131,218-229`).
- Output labels identify GPUI window draw wall time, host submission wall time, and animated host present-call intervals. It explicitly says compositor timestamps are unavailable and GPU execution time is unmeasured (`main.rs:134-197`). The README also states that the profiler adds instrumentation overhead and these values are not presented FPS (`README.md:25-49`).
- The baseline delta can return an error if histogram subtraction is incompatible; the code reports that error and does not fabricate timing values (`main.rs:104-153`).

## Findings and recommendations

1. **No blocking source defect.** The scheduler call and the re-created `gpu_canvas` support the stated fixed-scene draw workload. The GPUI snapshot labels stay within their documented measurement boundary.
2. **Capture sizing now has a pre-render source of truth.** The debug-only `ELECTROCAD_FRAME_PACING_WINDOW_SIZE` parser accepts the two documented sizes and falls back to 1440×900. `main` applies the selected size to `WindowBounds` before `cx.open_window` (`main.rs:82-105,11961-11979`), so the run starts with the requested bounds before the first Workbench render. Its parser test covers both presets, default behavior, zero, and an out-of-range string (`main.rs:90-105`). This is more reproducible than a Hyprland rule that would need separate map/configure timing validation.
3. **Some focused helper tests remain absent.** The new `frame_pacing_snapshot_since` subtraction and formatter have no dedicated regression tests. The caller's 3-second/240-request state transition also has no unit test. The initial-size parser is tested. These are bounded diagnostic helpers, so this is a low-priority test gap rather than a source blocker; tests should cover empty histograms, baseline subtraction across refresh buckets, and the maximum-request stop condition if the code remains.
4. **Manual native capture remains necessary.** Source inspection proves the viewport draw callback is rebuilt per scheduled frame, but does not establish the runtime count, visible scene, refresh-signal classification, or that the timer completes on Hyprland. Capture logs at both requested logical client sizes and 1920×1080@60 Hz, with the display restored afterward; report this as callback-driven host pacing rather than presented FPS.

No GUI session or display mode was changed during this source review. I did not run tests because the root agent has the feature-enabled test build in progress. The root agent requested a separate fresh review of the complete final diff, including this sizing override.

## Root follow-up

After this review, the root agent added focused tests for empty and nonempty
histogram formatting, the three-second/240-request redraw bound, and the
allowlisted initial-size presets. The feature-enabled Workbench suite then
passed all 343 tests on 2026-12-07. This closes the helper-test gap recorded in
finding 3 above; the independent source findings themselves were not changed.
