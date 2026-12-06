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

## Recommended remaining P1 #4 task

Add a controlled, non-input-limited measurement path for actual viewport
presentation cadence and GPU execution, or document why those measurements
are unavailable on this GPUI/wgpu integration. The 60 Hz gesture reports have
44–49 ms median draw-entry intervals while each 160-event synthetic gesture
takes about 6.1 s; named CPU draw phases average below 0.7 ms. These values do
not establish a renderer throughput regression, GPU duration, or 60 presented
FPS. Use presentation feedback or supported wgpu timestamp queries where
available; otherwise drive a controlled continuous animation independent of
synthetic pointer events. Report idle and active results separately at both
client sizes, and keep CPU, GPU, input, and presentation timings distinct. This
open follow-up is recorded under P1 #4 in [the backlog](../backlog.md).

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

This validation establishes only draw-entry cadence and CPU timings while the
host display reports a 60 Hz mode. The current hook does not measure
compositor presentation timestamps or GPU execution duration, so it cannot
prove 60 presented frames per second. The session exposes only injected
pointer input; physical mouse/trackpad behavior cannot be validated here. The
RTX 3080 is the available adapter, so a lower-capability GPU comparison
remains unavailable. GPUI/Bite distribution licensing, per-target notices,
and release approval are separate source/package audits, not questions a
Wayland run can close.
