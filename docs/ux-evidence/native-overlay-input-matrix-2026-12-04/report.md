# Native Wayland overlay input matrix follow-up

Date: 2026-12-04

## Setup

Hyprland 0.57.2 on HDMI-A-1 (3840×2160, scale 1). The workbench client reported `xwayland=false`. The app was resized to 1000×700 and 1256×756 at compositor position (100,100). The default geometry-free project was used; no project was saved. Every pointer event in this pass was compositor-injected through Hyprland Lua. Physical pointer and high-DPI behavior are not covered.

Exact global pointer coordinates, event order, window setup, and cleanup are in [input log](input-log.txt). SHA-256 values for all evidence frames are in [capture hashes](capture-sha256.txt).

## Verified

| Size | Case | Observation and evidence |
|---|---|---|
| 1000×700 | 1 px moved click begun on the actionable +X button | +X activated; the resulting camera is axis-aligned. See [before](1000-before-1px-control.png) and [after](1000-after-1px-control.png). Hashes differ as expected for a camera change. |
| 1000×700 | 2 px moved press/release from overlay panel background into +X | The camera and overlay showed no visual change; the before/after hashes match. Activation is inconclusive because +X was already active in the baseline. The press began on the panel background, not on the canvas, so this does not establish canvas-started release behavior. See [before](1000-before-subthreshold-release-control.png) and [after](1000-after-subthreshold-release-control.png). |
| 1000×700 | Threshold-crossing drag from canvas, release over the properties pane outside the viewport | The camera scene orbited and the controls remained visible; see [before](1000-before-outside-viewport-drag.png) and [after](1000-after-outside-viewport-drag.png). |
| 1256×756 | Resize while camera controls were open | The controls remained anchored inside the viewport; see [resized overlay](1256-overlay-after-resize.png). |
| 1256×756 | 3 px moved click begun on the actionable +X button | +X activated. See [before](1256-before-3px-control.png) and [after](1256-after-3px-control.png). |

The preceding [native overlay gate report](../native-overlay-gate-2026-12-04/report.md) also records blank-canvas click, a canvas-started subthreshold release into the non-actionable panel edge, threshold drag/release over the +X control, camera overlay visibility, and a single resize capture. Its own open limitations still apply; this pass does not upgrade those observations into broad focus or device coverage.

## Not verified in this pass

- The 1 px and 3 px actionable-control cases were tested at different window sizes; the full 1–3 px matrix was not repeated at each size.
- Canvas-started subthreshold release over an actionable control was not established. The prior 2 px canvas-started case released on the panel edge, not a button. At this overlay layout the actionable button is more than the subthreshold distance from the canvas boundary.
- A threshold-crossing release outside the viewport was tested at 1000×700 only. Release outside the window, an un-dragged release outside the viewport, and held-gesture resize remain open.
- The `init-once` fault was injected with `ELECTROCAD_VIEWPORT_FAULT=init-once` and `ELECTROCAD_VIEWPORT_FAULT_HOLD_MS=10000`. The log recorded an 894×577 initialization failure and successful recovery, but I did not deliver a pointer event during a visibly held banner. The existing banner screenshot is not input evidence.
- Metric-scale and routed-project overlays were not tested. The available tracked 70-point route example is schema v3; no tracked schema-v2 route fixture was found in the inspected evidence set. The default project does not display either overlay.
- Keyboard focus within the application was not measured. Hyprland showed the workbench as active during interaction and the original Ghostty active after cleanup; this does not prove that the focused control stayed unchanged.
- Physical pointer behavior, screen-reader focus, high-DPI scaling, and fractional scale remain uncovered.

No interaction defect was reproduced in the cases above. The result is partial native synthetic-input evidence, not completion of P1 #4.

## Cleanup

The workbench was closed without saving. The original workspace 1 and Ghostty focus were restored, and the cursor returned to (1562,782). The desktop was left with only the pre-existing Ghostty client.
