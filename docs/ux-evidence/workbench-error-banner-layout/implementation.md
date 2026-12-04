# Viewport error banner layout regression

**Date:** 2026-12-04  
**Scope:** Headless GPUI TestPlatform layout and state-transition coverage for the existing viewport error overlay at 1000×700 and 1256×756.

## Layout measurements

The regression lays out the normal Workbench at each size, then holds a long initialization diagnostic in the existing viewport error state. All coordinates are GPUI logical pixels. The test verifies that the overlay stays inside the viewport, begins below the status badge, does not intersect the camera controls, and contains a multi-line diagnostic text element whose bounds stay inside the overlay.

| Window | Viewport bounds | Status badge bounds | Camera controls bounds | Error overlay bounds | Diagnostic text bounds |
| --- | --- | --- | --- | --- | --- |
| 1000×700 | (176, 98), 602×382.5 | (189, 111), 412×29.5 | (584, 111), 181×29.5 | (193, 155), 568×104 | (206, 168), 542×78 |
| 1256×756 | (244, 98), 712×434.5 | (257, 111), 500×29.5 | (762, 111), 181×29.5 | (261, 155), 678×84.5 | (274, 168), 652×58.5 |

At both sizes the banner starts 14.5 logical pixels below the status badge. Its vertical position clears the camera-control row; the text wraps to multiple lines and remains within the banner. The full diagnostic is retained in Workbench error state and is assigned to a named AccessKit `Status` label. TestPlatform's accessibility adapter is inactive in this harness, so `debug_a11y_tree_json()` returns `None`; this test does not claim runtime verification of that accessible name.

## Recovery and input

The layout test uses the debug-only fault hold state to keep TestPlatform's unavailable GPU from overwriting the injected diagnostic with `NoDevice`. It then clears the Workbench error state and verifies that the overlay disappears and `viewport_surface_input_allowed(false)` permits input.

The adjacent `unavailable_viewport_ignores_surface_input_over_its_error_overlay` regression now toggles the same SurfaceInput harness from error to recovered state. It verifies the banner is removed and that pointer down/up events reach the handler after recovery. This verifies UI state and input gating; TestPlatform cannot recreate a real wgpu surface, so no GPU-renderer recovery is claimed.

## Validation

Focused overlay and input checks passed:

```sh
cargo +1.97.1 test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support viewport_error_overlay_hit_test -- --nocapture
```

Full workbench validation passed (305 tests):

```sh
cargo +1.97.1 test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support
cargo +1.97.1 clippy --manifest-path prototypes/workbench-ui/Cargo.toml --all-targets --features gpui-test-support -- -D warnings
cargo +1.97.1 build --manifest-path prototypes/workbench-ui/Cargo.toml
cargo +1.97.1 fmt --manifest-path prototypes/workbench-ui/Cargo.toml --check
git diff --check
```

## Native Wayland review

The fresh native review confirmed the full diagnostic remained legible and clear of the badge and camera controls at both sizes. AT-SPI exposed the overlay as a `status bar` with the complete diagnostic name. After the injected first-initialization failure expired, rendering returned at both sizes; the camera controls also worked after recovery. See the [Wayland critic report and screenshots](../viewport-error-banner/wayland-critic.md).

This was an application-level one-shot initialization fault, not a real GPU device-loss event. Spoken screen-reader output and physical pointer input were not tested. At 1256×756, an early post-expiry capture showed a blank canvas before a later capture showed rendering again about five seconds afterward. That observation is tracked as a separate follow-up; this report does not claim immediate recovery on every frame. The parent P1 #4 release review remains open.
