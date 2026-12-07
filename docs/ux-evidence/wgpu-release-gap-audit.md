# P1 #4 direct-wgpu release gap audit

## Completed validation slice

The suggested native 60 Hz Wayland capture is complete at 1920×1080@60 for
1000×700 and 1256×756 clients. It adds `Viewport::draw` entry intervals and
CPU call timings at both sizes and compares the 1000×700 result with the
existing 30 Hz capture. A fresh independent Wayland critic reproduced both
batches, verified orbit/resize and unchanged project/run state, and confirmed
restoration to the original monitor/workspace/window/cursor state. See the
[capture report](frame-pacing-wayland-60hz/report.md) and [independent
critic](frame-pacing-wayland-60hz/critic/report.md).

The capture report's initial statement that the diagnostics hook was one-shot
per process was incorrect and is corrected. The hook restarts its sample batch
for each pointer interaction; the original wide-client attempt missed the
viewport canvas. The critic reproduced both batches in one process.

## Completed input-independent profiler slice

The Workbench now has a debug-only `frame-pacing-profiler` feature and an
environment-gated, three-second fixed-scene redraw. A pre-render size preset
sets the client to 1000×700 or 1256×756. The feature-enabled source/test checks
pass, and a fresh source review confirmed that each scheduled Workbench redraw
rebuilds the `gpu_canvas` and runs the viewport draw callback. The mode does not
change project, camera, selection, or simulation state. See the [profiler
implementation report](frame-pacing-wayland-profiler/report.md) and [source
review](frame-pacing-profiler-source-review.md).

Root and independent critic runs were repeated on Hyprland 0.57.2 at
1920×1080@60, scale 1, for both exact client sizes. `Window::draw` medians were
41.2–41.4 ms at 1000×700 and 43.6–44.4 ms at 1256×756. In the critic runs,
GPUI classified zero frames on time, 64/61 late, and 128/122 missed refreshes
against the reported 16.667 ms interval. The independent critic also verified
visible layout, post-run responsiveness, unchanged design/simulation state,
and compositor/workspace/display cleanup. Raw summaries and screenshots are in
the [critic evidence](frame-pacing-wayland-profiler/critic/report.md).

This measures the full GPUI Workbench redraw, not an isolated GPU viewport
pass. It reveals a likely CPU-side frame-work issue for continuously requested
full-window redraws, but does not attribute the cost to any one view or prove
that a frame reached the display. The profiler adds instrumentation overhead.

## Remaining P1 #4 work

The bounded native Wayland captures now attribute the full `Window::draw`
cost to request-layout, prepaint, and paint and include named view self-time.
Across three runs each at 1000×700 and 1256×756, prepaint averaged 26.166 ms
and 26.529 ms; paint averaged 11.825 ms and 13.170 ms; request-layout
averaged 3.700 ms and 3.832 ms. Static process CPU samples were 0–0.01 s over
three seconds. The Workbench view accounts for only about 1.5–1.6 ms of
prepaint, leaving GPUI element/layout prepaint as the next CPU attribution
task. These are instrumented debug CPU timings; compositor presentation and
GPU execution remain unavailable. See the [native report and evidence
review](workbench-draw-phase-wayland-critic/report.md), [source
investigation](workbench-draw-cost-investigation.md), and [source
review](workbench-draw-phase-source-review.md).

Remaining performance follow-ups:

- The fixed-scene viewport recorder and its independent source, Wayland, and
  evidence reviews are complete. Two native runs at each client size produced
  complete 60-call batches with no failures. `Viewport::draw` averaged
  0.652/0.656 ms at 1000×700/1256×756, while GPUI paint averaged
  11.832/13.268 ms; the viewport accounts for about 5% as an unpaired scale
  comparison. These are CPU method timings, not GPU execution or presentation
  measurements. The brief interaction check preserved clean project and Ready
  simulation state, and the capture restored the original desktop. See the
  [prototype diagnostics notes](../../prototypes/workbench-ui/README.md#bounded-wayland-frame-pacing-diagnostic),
  [capture report](viewport-cpu-wayland-critic/report.md), [source
  review](viewport-cpu-capture-source-review.md), and [evidence
  audit](viewport-cpu-capture-evidence-audit.md).
- Attribute GPUI element/layout prepaint work and optimize one measured
  contributor, with before/after capture and UI state checks.
- Investigate an app-facing Wayland presentation-feedback path and a
  capability-checked timestamp-query request for GPUI's shared wgpu device.
  The current stack exposes neither exact compositor presentation feedback
  nor GPU execution timestamps. Keep both explicitly unavailable until such a
  path is added and validated.

These open items remain under P1 #4 in [the backlog](../backlog.md).

## Checks already covered; avoid repeating them

- Direct-wgpu viewport rendering, camera orbit, and mesh/route picking have
  native Wayland evidence at 1000×700 and 1256×756 at scale 1.
- The 2026-12-04 fresh fractional-scale critique clicked the Battery mesh at
  both sizes at scale 1.25 and observed the inspector/viewport selection
  follow. The 2026-12-05 live 1×→1.25×→1× transition checked redraw and
  hierarchy selection while the app remained open, but did not retest mesh
  picking.
- Camera controls, resize, subthreshold overlay gestures, and held application
  error-banner clicks have paired native evidence. These reports use synthetic
  Hyprland input.

## Limits and unavailable evidence

The Workbench profiler reports `wl_surface.frame`-paced GPUI work and host
submission intervals, not compositor presentation timestamps, presented FPS,
or GPU duration. It cannot close the GPU/Wayland release question. Physical
mouse/trackpad input remains unvalidated, the RTX 3080 is the only available
adapter, and GPUI/Bite distribution licensing, per-target notices, and release
approval are separate source/package audits.
