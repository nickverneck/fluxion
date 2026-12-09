# P2 #65 native terminal-marker / probe-chip overlap fixture

## Fixture

Use [native-overlap-fixture-v5.json](native-overlap-fixture-v5.json), SHA-256 `a5abcce1dbaae28b610edb0b644cc61cb40a94875decde35bac35ecc09512bfc`. It keeps the routed wire geometry and circuit from the prior four-anchor fixture but authors only two view-only terminal locations:

- BatteryPositive: `(-10, +10, 0)` m.
- BatteryNegative: `(+10, -10, 0)` m.

The diagonal anchors dominate camera fitting. LoadA and LoadB intentionally have no authored location, so they do not occupy the next safe chip slot. These are display-test coordinates; they do not assert physical terminal contact or route attachment.

## Camera pose

Open the fixture at 1000×700 or 1256×756, keep the fitted scene, snap to **+Z**, then pan the view downward by 5 logical pixels with the middle mouse button. In the camera API this is `CameraState::pan(0.0, 5.0)`. This places the BatteryPositive marker outline across the initial top-left candidate at `(16, 90)`. The chip should move right on the top row; clicks must still reach the canvas.

The TestPlatform projection reference was measured only after the Viewport replaced Results and settled. It is not a native-display assertion:

| Window | Canvas origin and extent | BatteryPositive center, canvas-local | Initial top-left candidate | Expected relocation |
| --- | --- | --- | --- | --- |
| 1000×700 | `(177, 136.5)`, `600×343` | `(202.6, 87.7)` | `(16, 90)` | `(256, 90)` |
| 1256×756 | `(245, 136.5)`, `710×395` | `(242.8, 101.0)` | `(16, 90)` | `(288, 90)` |

The reserved candidate rectangle is 260×40 logical pixels. The largest marker outline extends into that rectangle in both reference layouts, and `magnetic_probe_overlay_origin` selects the listed next safe slot. The TestPlatform regression checks rectangle intersection, relocation, and the rendered chip origin against live canvas bounds.

## Native critic sequence

On Wayland, measure the actual canvas bounds rather than assuming the TestPlatform sizes. With a completed run and the viewport visible:

1. Load the fixture, snap +Z, apply the 5 logical-pixel downward pan, and capture the marker plus relocated chip. Record the actual BatteryPositive center and visible chip bounds. Confirm the old top-left candidate truly intersects the marker outline and the chip is elsewhere.
2. Select a different object first, then click the BatteryPositive marker center and verify its terminal ID/selection and inspector focus. Keep the project fixture unsaved.
3. Click an unoccupied blank portion of the relocated chip and verify viewport input is not intercepted. Record camera/selection before and after this blank-area click.
4. Compare the completed run, selected sample, Results values, and energy ledger before and after. Expected outcome: these values are unchanged; marker selection/focus may change only in the explicit marker-pick step.

Capture screenshots, accessible bounds/tree, input log, state comparisons, fixture/binary hashes, and desktop cleanup in the fresh Wayland report. The coordinates and relocation table above are implementation/test references only; native evidence must record measured screen values.
