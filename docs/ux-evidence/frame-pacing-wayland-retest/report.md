# Native Wayland frame-diagnostics retest

> **Historical, superseded run:** This capture predates active-gesture-scoped collection. Its draw intervals include time outside continuous pointer input and are invalid as frame-pacing evidence. Raw logs are retained for the recorder history; use the [final gesture-scoped report](../frame-pacing-wayland-final/report.md) for the bounded Wayland measurement.

Date: 2026-12-01

## Setup

- Hyprland 0.57.2, native Wayland (`xwayland=false`), 3840×2160 display at scale 1 and 30.00 Hz.
- Debug workbench launched with `ELECTROCAD_FRAME_DIAGNOSTICS=1`, then floated/resized to 1000×700 on workspace 4.
- The viewport is the fixed illustrative V1 scene. Camera changes are view-only; no project was saved, geometry or physical parameters edited, or simulation run.
- The first app screenshot is [initial-1000x700.png](initial-1000x700.png); the later middle-drag result is [after-pan-1000x700.png](after-pan-1000x700.png). Battery remained selected.

## Findings

The earlier warm-up run sent 30 +X/−X snap pairs and emitted two 60-draw summaries. The first interval summary included startup idle and the second came from discrete button clicks, so neither is a steady-input pacing measurement. After the second complete batch, a five-second static wait produced no further complete summary; the recorder does not expose the count of any buffered partial batch.

A post-fix 70-step middle-drag emitted another 60-draw summary, but its maximum interval was 135,139.016 ms. The interval is consistent with a long idle gap from a trailing partial batch before the drag; this output is unusable as frame-pacing data. Its CPU timings are raw CPU wall times only. All three raw summaries are in [diagnostic-batches.txt](diagnostic-batches.txt).

A final fresh-process attempt skipped the snap warm-up and started one 70-step middle-drag immediately after the app was resized and its initial frame appeared. The viewport camera changed while Battery remained selected, but no complete 60-draw batch appeared during the three-second drag or the following five-second static wait. The partial callback count is unavailable, so this run has no timing result.

## Limits

`draw_interval` describes intervals between `Viewport::draw` method entries, not compositor presentation. The other metrics measure CPU wall time, not GPU execution duration. The display's 30 Hz refresh is context only; this check establishes no displayed FPS, GPU time, 60 Hz behavior, or clean continuous-input interval distribution. The 1256×756 size was not attempted.

The app was closed and focus returned to workspace 1. No source/backlog changes or commit were made.
