# Native Wayland frame diagnostics

## Environment

- Hyprland 0.57.2 on Wayland, output HDMI-A-1 at 3840×2160, scale 1, **30.00 Hz**.
- Debug app built from the current source with `cargo build --bin electrocad-workbench-prototype` in `prototypes/workbench-ui`; diagnostics enabled with `ELECTROCAD_FRAME_DIAGNOSTICS=1`.
- App client was 1000×700 at (1420, 730). Screenshots are cropped to that client region.

## Gestures and result

1. Middle-drag across blank viewport, 120 absolute-motion steps at 25 ms. The camera panned; the Battery selection remained. No full diagnostic summary appeared. The interaction ended without a summary, so the partial sample count is unknown.
2. One blank-canvas left-drag, 160 steps at 30 ms, used as the bounded fallback to check the direct `SurfaceInput` path. It produced exactly one batch of **60 successful `Viewport::draw` calls** and **59 within-gesture draw-entry intervals**.

The batch reports interval min/mean/p50/p95/max of **56.036/67.105/66.654/69.618/100.155 ms**. There is no multi-second idle-sized interval in this gesture. These are draw-entry intervals, not compositor presentation times or FPS; the CPU phase values are wall time, not GPU duration. At the display's 30 Hz refresh, the measured median draw-entry interval was about 66.7 ms.

After release, I waited at least five seconds. **No further full batch appeared.** This does not establish a zero partial-draw count.

No project data was edited or saved, no simulation was run, and the selected Battery remained selected. `before-middle-drag.png` shows the frame before the middle drag, and `after-left-drag.png` shows the frame after the subsequent left drag; they are not a paired animation of one gesture.
