# Workbench full-window draw cost investigation

Date: 2026-12-07
Scope: source and evidence review only. No application source was changed and no display mode was changed.

## Finding

The pinned GPUI version exposes enough public profiler data to separate each full `Window::draw` into request-layout, prepaint, and paint time, and to name slower stateful views within those phases. The current capture reports only whole-window histograms, so its 41–45 ms duration cannot yet be assigned to a Workbench phase.

The safest next measurement is to collect GPUI's public foreground journal during the existing bounded redraw workload, and add a bounded CPU timer around the `gpu_canvas` callback / `Viewport::draw` call. That will separate Workbench-side CPU phase cost from viewport callback CPU cost. It will not measure GPU execution or compositor presentation.

## Evidence from existing captures

The native Wayland fixed-scene capture used a debug build with the optional `frame-pacing-profiler` feature, at 1920×1080/60 Hz, scale 1. At 1000×700, 67 redraws produced 41.222 ms `Window::draw` p50 and 42.918 ms mean; at 1256×756, 63 redraws produced 44.368 ms p50 and 45.682 ms mean. The independent critic repeated the runs and measured means of 42.294 ms and 44.732 ms respectively. Both sizes were classified late against 16.667 ms, with no frames classified on time. See [capture report](frame-pacing-wayland-profiler/report.md#results) and [critic report](frame-pacing-wayland-profiler/critic/report.md#profiler-results).

That run continuously requested redraws of the unchanged Workbench scene for about three seconds. It did not change project, camera, selection, or simulation state. The current hook begins in `Workbench::render`, records a histogram baseline, and requests animation frames until the duration or 240-request cap is reached: `prototypes/workbench-ui/src/main.rs:53-59, 273-318, 10482-10485`.

The earlier viewport-only pointer-gesture capture measured `Viewport::draw` CPU call means of 0.653 ms and 0.665 ms at those sizes. It measured prepare/encode, `queue.submit`, `paint_texture`, and full-call CPU durations for 60 calls per size. It is a different workload: the hook collects only while viewport pointer-interaction diagnostics are active (`prototypes/workbench-ui/src/viewport.rs:902-973, 1116-1128, 1241-1259`). These results do not isolate or explain the full Workbench draw. See [gesture report](frame-pacing-wayland-60hz/report.md#results).

The fixed-scene results are GPUI host-side draw/present-call data, not GPU timings, compositor presentation timestamps, or delivered FPS. Both reports explicitly say GPU execution and compositor presentation timestamps were unavailable (`frame-pacing-wayland-profiler/report.md:50-64`). The profiler feature also adds instrumentation overhead; the captures do not quantify that overhead.

## Pinned GPUI API feasibility

The UI crate pins `bite-gpui` 1.25.203 and has an opt-in `frame-pacing-profiler` feature that enables `gpui/profiler` (`prototypes/workbench-ui/Cargo.toml:12-17, 27-30`). The corresponding source is in `~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/bite-gp-authoring-1.25.203/`.

The foreground journal is the useful public API:

- `Context<T>` dereferences to `App`, so `cx.foreground_journal().collector()` is available from `Workbench::render` when the profiler feature is enabled (`src/app/context.rs:20-38`; `src/app.rs:2199-2204`). The app installs the journal at construction under that feature (`src/app.rs:814-816`).
- `gpui::profiler::journal::ForegroundJournal::collector()` creates an independent collector; `ForegroundJournalCollector::collect_unseen()` returns public entries and a `lost` count (`src/profiler/journal.rs:1274-1351`). Check `lost == 0` before treating the sample as complete.
- `ForegroundJournalEntry::Event(ForegroundEvent::Draw(FrameTiming))` exposes `draw_start`, `draw_end`, `window_id`, and `phases`. `DrawPhases` has `request_layout`, `prepaint`, and `paint` durations (`src/profiler/journal.rs:79-92`; `src/profiler.rs:795-831`). Those totals are recorded by GPUI around its root layout/prepaint/paint passes (`src/window.rs:4239-4286`). The full draw duration is `draw_end - draw_start`.
- `ForegroundJournalEntry::Event(ForegroundEvent::View(ViewTiming))` exposes static view type name, phase, interval, and `self_duration`. GPUI subtracts nested-view time and records a view phase only when its self time is at least `VIEW_TIMING_FLOOR` (500 µs) (`src/profiler.rs:858-880, 1376-1399`). The view wrapper instrumentation records request-layout, prepaint, and paint phases (`src/view.rs:344-367, 381-413, 421-447`).

No `set_trace_enabled` call is required for these journal records. `FrameTimingCollector` is a different API for the frame-event trace buffer; its frame events are explicitly a no-op unless tracing is enabled (`src/profiler.rs:1606-1648`). Use the foreground journal for this capture.

The app opens a stateful `Workbench` entity as its single runtime window root (`prototypes/workbench-ui/src/main.rs:12001-12021`). Therefore `Workbench` can appear by its `type_name` in `ViewTiming`. The other `Render` implementations found in `main.rs` are test probes. Most visible UI sections are helper functions that construct ordinary elements, not separately named `Render` views; per-view events will not provide a row for each panel/control. GPUI's stateful-view timings also omit phases below 500 µs and have no `window_id` field. In the present single-window app, match `ViewTiming` intervals to the enclosing `FrameTiming` interval; if extra windows are introduced, attribution needs a window-scoped mechanism.

`Window::frame_duration_snapshot()` exposes histograms only; it has no phase or per-view breakdown (`src/window.rs:4084-4087`, `src/profiler.rs:993-1007`). The debug frame overlay also does not show phase attribution: Full mode displays current/percentile/max draw durations and frame count (`src/debug_overlay.rs:168-189` in the pinned crate). The frame pipeline paints that overlay into the scene (`src/window/frame_pipeline.rs:138-147`), so leave it hidden for a baseline capture.

## Viewport boundary and what the data can establish

GPUI's `gpu_canvas` is an ordinary element whose one-shot callback runs during GPUI's paint phase (`src/elements/gpu_canvas.rs:16-24, 260-276`). The Workbench creates that callback in `viewport_panel`, which calls `viewport.draw` (`prototypes/workbench-ui/src/main.rs:21239-21305`). Thus:

- `FrameTiming.phases.paint` includes the `gpu_canvas` callback and `Viewport::draw`, mixed with the rest of UI painting.
- GPUI's per-view timings will not identify `gpu_canvas` as its own view.
- A `std::time::Instant` timer around the callback and/or its `viewport.draw` call can separately measure CPU wall time. Existing viewport instrumentation already times `Viewport::draw`, but its interaction gate must be extended or reused for a fixed-scene diagnostic (`viewport.rs:892-973, 1253-1259`).
- These CPU timers include submission-call overhead and can show CPU waiting, but do not measure completion of queued GPU commands. GPU execution still requires supported timestamp queries or an external GPU profiler; surface submission time is a separate platform callback.

The Workbench render body also rebuilds a large element tree each invocation, clones shared handles, checks layout-dependent state, creates hierarchy rows, and calls panel builders (`prototypes/workbench-ui/src/main.rs:10482-10574, 10662-10705`). This is concrete source structure, not proof that those operations dominate the 41–45 ms.

## Measurement plan

1. Keep the existing `frame-pacing-profiler` debug feature and fixed-scene redraw trigger. At diagnostic start, create a `ForegroundJournalCollector` from `cx.foreground_journal()`. Drain it on each subsequent Workbench render, after the preceding frame has completed; finish after the bounded interval and include all frames collected before the stopping render. Keep `Window::draw` histograms as a cross-check.
2. For every `Draw` event belonging to the Workbench window, report `draw_end - draw_start` and `request_layout`, `prepaint`, and `paint` distributions. Match `View` events by their timestamps to each draw interval, aggregate `self_duration` by `(type name, phase)`, and report the largest contributors. Report collector `lost` entries and measured frame counts; reject or flag any run with journal discontinuities. Do not sum inclusive wall-time intervals; use the GPUI-provided self durations.
3. Add bounded per-frame CPU samples around the full `gpu_canvas` callback and the `Viewport::draw` call. Emit one summary at the end, not per-frame logs. Record both successful and failed/skipped viewport callbacks so the counters reconcile with frame count. Keep the existing CPU/GPU distinction in the output labels.
4. Repeat the same 1000×700 and 1256×756 conditions three times on the current 60 Hz Hyprland mode, with the same project, camera, selection, and no pointer input. Use about three seconds per run to match existing evidence and aggregate the repeated runs; preserve the raw per-run results. Capture the hidden-overlay condition only. A separate static-idle observation can confirm the animation stops, but it is not a substitute for continuous-redraw phase timings.
5. Compare phase sums with full `Window::draw`. A large request-layout total points toward Workbench render/tree construction or layout requests; a large prepaint total points toward layout/prepaint work; a large paint total with a small measured viewport callback points toward other GPUI paint work; a large paint total with a similarly large viewport callback localizes CPU cost to the viewport path. A large remainder (`draw duration - three phase totals`) means the current phase split did not account for time elsewhere in GPUI's frame pipeline; investigate that code path before changing the UI. These are decision rules for the next measurement, not current conclusions.
6. After locating the dominant measured phase, create one narrow optimization task, make one change, and rerun the same capture plus selection/scroll responsiveness checks. Compare both cost and visual behavior; do not optimize from code inspection alone. Keep GPU timestamp-query investigation separate because CPU phase data cannot establish GPU duration.

The current captures have only about 60–67 measured frames each, which is useful to localize the order-of-magnitude issue but gives a noisy p95. Repeating identical bounded captures is safer than changing the monitor mode or piling on more profiler overlays.

## Hypotheses to test, not findings

- The 41–45 ms could be dominated by Workbench view construction, GPUI layout/prepaint, other GPUI paint work, the `gpu_canvas` callback, or an unaccounted GPUI frame-pipeline portion. Existing data cannot rank these.
- Full-scene rebuild activity may create avoidable repeated UI work. The render source contains tree construction and panel assembly on each `Workbench::render`, but whether caching or reducing invalidations helps must be measured first.
- Profiler instrumentation may increase measured durations. Repeated measurements with the same feature improve reproducibility but do not quantify its overhead; a separate feature-off comparison needs a different timing source and must not be compared as if it had identical instrumentation.

## Native follow-up

**Yes.** The GPUI source review settles API feasibility without a native run, but numeric attribution and any post-optimization confirmation require launching the Workbench on the target Wayland setup. This can be done without changing display mode: keep the verified 60 Hz configuration used in the existing reports, preserve the exact window sizes, and collect the journal and CPU samples in the bounded diagnostic. The implementation and aggregation logic can be unit-checked independently; those checks do not replace the native capture.
