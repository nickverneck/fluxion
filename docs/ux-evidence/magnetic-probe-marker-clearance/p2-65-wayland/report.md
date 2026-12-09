# P2 #65 native Wayland overlap and picking review

## Verdict

The actual BatteryPositive diamond intersected the overlay's original top-left candidate at both native sizes. The viewport moved the chip to the measured safe position instead. Clicking the marker selected Battery and opened the BatteryPositive coordinate editor with X focused. Clicking blank padding inside the relocated chip left selection and camera unchanged; the focused X entry lost focus to the application frame. The one-hour result and energy ledger stayed identical.

## Exact build and environment

- Source: `prototypes/workbench-ui/src/main.rs`, SHA-256 `b5adbfe6bdf12571574ccb200b1c73b441fb944b88c9c696a19810118ff3e7db`.
- Release binary: `prototypes/workbench-ui/target/release/electrocad-workbench-prototype`, SHA-256 `cfed6e6929212de3e8f65d888b247befa1e5d5fdc0999818de5d9936c412cdf8`.
- Fixture: [native-overlap-fixture-v5.json](../native-overlap-fixture-v5.json), SHA-256 `a5abcce1dbaae28b610edb0b644cc61cb40a94875decde35bac35ecc09512bfc`.
- Native client: Wayland (`xwayland=false`) on Hyprland 0.57.2, 3840×2160 at scale 1. The Workbench ran at 1000×700, then resized to 1256×756 while retaining the same completed run.
- The one-hour run completed at 3600 s with 3,600 reports before interaction. BatteryPositive began selected; each picking case first selected Outbound so the marker click had to change the selected component.
- Pointer input used compositor-delivered synthetic UInput clicks; camera pan used a synthetic middle-button drag. This is native compositor dispatch testing, not physical-device input.

## Native overlap and relocation

The fitted scene was snapped to +Z and panned down five logical pixels. Measurements come from the native screenshots and AT-SPI canvas/chip bounds, not from TestPlatform projections:

| Window | Native canvas bounds (window-local) | BatteryPositive fill bounds | Center (window-local) | Old chip candidate (window-local) | Actual relocated chip |
| --- | --- | --- | --- | --- | --- |
| 1000×700 | `[177,136,600,344]` | `[372,217,386,230]` | `(378.83,223.34)` | `[193,226,260,40]` | `[433,226,197,29]`; canvas-local origin `(256,90)` |
| 1256×756 | `[245,136,710,396]` | `[480,230,494,243]` | `(487.00,236.74)` | `[261,226,260,40]` | `[533,226,197,29]`; canvas-local origin `(288,90)` |

The fill bounds are pixel bounds for the rendered BatteryPositive color. Its single-symbol outer diamond radius is 9.45 logical px, from the reviewed marker geometry. At 1000×700, the marker center is 2.66 px above the old candidate's top edge, so its outer diamond intersects the candidate by about 6.79 px. At 1256×756, the marker center is inside the old candidate. In both cases the actual chip is elsewhere and clears the marker. The [geometry record](native-overlap-geometry.json) contains the derived rectangles and pixel coordinates; [setup captures](overlap-setup-1000x700.png) and [the resized capture](viewport-run-1256x756.png) show the real layouts.

## Marker selection and blank-chip click

At 1000×700, Outbound was selected first. A native click at window-local `(379,223)` (compositor screen `(1799,953)`) selected Battery, opened the BatteryPositive editor, and focused its X entry. At 1256×756, a click at window-local `(487,237)` (screen `(587,337)`) did the same. The [1000×700 pick snapshot](marker-pick-1000x700.json) and [1256×756 pick snapshot](marker-pick-1256x756.json) show the selected hierarchy item and focused coordinate.

At each size, a second click landed in the blank left padding inside the relocated chip: `(437,239)` at 1000×700 and `(537,239)` at 1256×756. Battery remained selected, the status chip stayed at the same bounds, and the focused X entry lost focus to the application frame. The viewport screenshot crop was pixel-identical before and after each click (zero changed pixels), showing no camera movement. The click-through comparison is in [clickthrough-invariance.json](clickthrough-invariance.json). The click point was over empty canvas; the prior [P2 #63 native report](../wayland-critic/report.md) separately records a chip-surface click over the Return route selecting that wire.

## Results and energy ledger

The baseline Results snapshot after the one-hour run was compared with Results snapshots after marker selection and the blank-chip click at both window sizes. **All 52 selected result and energy-ledger nodes match** by role, name, description, text/value, enabled state, and selected state. This includes sample 3600 of 3600, all four charts, magnetic-probe limitation text, local-conductor values, completion state, all eight ledger entries, and the residual. See [results-invariance.json](results-invariance.json). Bounds and focus were omitted because the interface resized and focus appropriately moved during picking.

The fixture's magnetic-probe sample is singular on a conductor; Results explicitly reports the limitation and that no zero field was substituted. The no-fit chip fallback and complete Results explanation were already confirmed in the [P2 #63 native report](../wayland-critic/report.md). The updated measured-layout no-fit/fallback and Results assertions pass in the 32-test `magnetic_probe` filter; independent source review approved the exact #65 source.

## Cleanup and evidence integrity

The Workbench and portal closed, `/tmp/electrocad-probe-marker-overlap` was removed, and cleanup restored workspace 4, the recorded cursor position, and the original disabled AT-SPI/toolkit-accessibility/screen-reader state. Before/after environment snapshots and `SHA256SUMS` accompany this report.
