# Fresh native Wayland overlay UX review

Date: 2026-12-04

## Setup

- Hyprland 0.57.2, native Wayland (`xwayland=false`), 3840×2160 output at scale 1.
- The debug workbench ran on a disposable workspace. `hyprctl clients -j` confirmed 1000×700 and 1256×756 client sizes.
- The viewport fault was injected with `ELECTROCAD_VIEWPORT_FAULT=init-once` and `ELECTROCAD_VIEWPORT_FAULT_HOLD_MS=10000`. Its startup log reported an 894×577 px initialization failure and later `[viewport] recovered after a successful draw`.
- Pointer input was synthetic through Hyprland Lua dispatch: `hl.dsp.cursor.move`, `hl.dsp.send_shortcut({ key = "mouse:272" })`, and `hl.dsp.send_key_state({ key = "mouse:272", state = "down"|"up" })`. These events reached the native Wayland app; no physical pointer was used.
- All captured interaction cases ran at 1000×700. The 1256×756 check covered the visible camera controls during resize, not pointer gestures.

## Results

| Case | Result |
|---|---|
| Blank-canvas click | Battery remained selected and the camera view stayed unchanged. The matched before/after captures are pixel-identical; see [before](retake-controls-open-before-blank-1000x700.png) and [after](retake-controls-open-after-blank-1000x700.png). |
| Click the View controls button | The camera overlay opened. Battery remained selected. See [camera controls opened](camera-pointer-1000x700.png). |
| Canvas-started 2 px press/release into the camera overlay panel | The overlay stayed open and Battery remained selected. The release was just inside the overlay panel edge, not on a snap button. See [sub-threshold release](subthreshold-release-overlay-1000x700.png). |
| Threshold-crossing drag from canvas to the +X snap button | The camera orbited; the +X snap did not activate and Battery remained selected. The before/after pair shows the overlay open throughout; see [before](retake-controls-open-before-threshold-drag-1000x700.png) and [after](retake-controls-open-after-threshold-drag-1000x700.png). |
| 3 px press/release ending outside the viewport | Battery remained selected. A post-gesture frame was captured, but there is no matched camera frame from immediately before this gesture, so the camera-unchanged observation is unverified. See [post-gesture frame](outside-release-1000x700.png). |
| Resize while camera controls were visible | The controls stayed anchored in the viewport at 1256×756. See [resized overlay](camera-controls-resized-1256x756.png). |
| Injected init failure and recovery | The visible diagnostic was captured at 1000×700 and the viewport subsequently redrew. See [error banner](error-banner-1000x700.png), [recovered 1000×700](recovered-1000x700.png), and [recovered 1256×756](recovered-1256x756-crop.png). |

No new interaction defect was reproduced in these cases.

## Paired capture verification

The paired retake ran against the native Wayland client at `(100, 100)`, 1000×700, with `xwayland=false`. Each screenshot was captured after the synthetic cursor moved outside the client. The blank-click before/after pair is pixel-identical: 0 changed pixels, with SHA-256 `5994db654e5f9af55a868d65396fc83923968b373a3e25778d71fe708c217630` for both frames. The threshold-drag before/after pair differs in 26,435 pixels (`5994db654e5f9af55a868d65396fc83923968b373a3e25778d71fe708c217630` before; `d0e76fcb862e9e9080d2653c44a87d4d44462830c2716e48e9c41bffabf7982b` after), with changes across the viewport scene. The post-drag view remains oblique, so it shows an orbit rather than the +X snap. Battery remained selected in both frames. The checksum list is also in [retake hashes](retake-hashes.txt); exact injected coordinates and event order are in the [retake input log](retake-input-log.txt). The input was compositor-injected, not physical.

## Still open

- The error banner was captured and recovery was logged, but I did not complete a pointer event while the banner was visibly held. One later click attempt happened after the fault had already recovered; it is not counted as banner input coverage.
- The default geometry-free project does not show the metric ruler or route overlays. Those overlays and their input behavior were not tested.
- The full pointer matrix was not repeated at 1256×756. Focus state after pointer gestures was not measured: the later test process did not expose an AT-SPI application connection, and no reliable focused-state capture was available.
- 1 px and 3 px moved clicks onto actual camera controls, camera-state preservation for a 3 px release outside the viewport, drag release outside the window, resize during a held gesture, and error/metric/route overlay combinations remain untested.
- Hyprland input was compositor-injected; physical mouse behavior and high-DPI scaling remain separate checks.

## Headless check

Ran:

```sh
cargo +1.97.1 test --manifest-path prototypes/workbench-ui/Cargo.toml \
  --features gpui-test-support --bin electrocad-workbench-prototype \
  viewport_error_overlay_hit_test
```

Result: 3 passed, 0 failed. This covers the GPUI event-order and release-target tests with synthetic TestPlatform events; it does not replace the native gesture observations above.

## Cleanup

The critic-owned workbench was closed, focus returned to workspace 1, the pre-existing Ghostty window was active again, and `org.a11y.Status.IsEnabled` was restored to `false`. The Chrome window observed on workspace 4 was left untouched.
