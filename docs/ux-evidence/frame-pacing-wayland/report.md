# Native Wayland frame-diagnostics smoke check

> **Historical, superseded run:** This capture predates active-gesture-scoped collection. Its draw intervals include time outside continuous pointer input and are invalid as frame-pacing evidence. Raw logs are retained for the recorder history; use the [final gesture-scoped report](../frame-pacing-wayland-final/report.md) for the bounded Wayland measurement.

Date: 2026-12-01

## Setup

- Hyprland 0.57.2, native Wayland (`xwayland=false`). The active output is 3840×2160 at scale 1 and 30.00 Hz (`hyprctl monitors -j`).
- Debug workbench binary, launched with `ELECTROCAD_FRAME_DIAGNOSTICS=1`, floating at 1000×700 on workspace 4.
- The initial screenshot is [initial-1000x700.png](initial-1000x700.png); the final still frame is [after-interaction-1000x700.png](after-interaction-1000x700.png).
- No project was saved, no geometry or physical parameters were edited, and no simulation was run. Camera and hierarchy selection were view-only changes.

## Interaction and recorder output

A 100-step left-drag orbit was sent with 25 ms between pointer moves. The camera changed. The test then sent 30 pairs of absolute-pointer +X/−X snap clicks, followed by another 100-step orbit. The debug recorder emitted three batches of 60 `Viewport::draw` entries. Raw output is preserved in [diagnostic-batches.txt](diagnostic-batches.txt).

The interval summaries are **not valid frame-pacing measurements**. The recorder carries `previous_draw_start` across a batch clear, so the first interval in each batch includes the potentially long idle/setup time since the prior batch. This produced maxima of 77,626.047 ms and 68,891.361 ms. The middle batch's 122.042 ms maximum also came from discrete snap clicks, not continuous renderer throughput. No clean, continuous-interaction interval batch was captured.

The CPU fields are raw CPU wall-time measurements for preparation/encoding, the `queue.submit` call, `paint_texture`, and the `Viewport::draw` method. They are not GPU execution duration. The interval is between `Viewport::draw` entries, not compositor presentation timestamps. The display's 30 Hz refresh is recorded as setup context only; this run does not establish presented FPS, GPU timing, or 60 Hz behavior.

After the final screenshot, I waited five seconds without interaction. No additional complete 60-draw summary appeared. Because partial batches are buffered, this does not establish that there were zero viewport draws while idle.

## Limitation found

For a later clean pacing measurement, reset `previous_draw_start` when each 60-sample batch is emitted, or explicitly exclude the first interval from each batch. The current raw output is retained as a recorder smoke check only; do not use it to approve frame pacing or performance.

The app was closed and focus returned to workspace 1. No 1256×756 measurement was attempted in this bounded run.
