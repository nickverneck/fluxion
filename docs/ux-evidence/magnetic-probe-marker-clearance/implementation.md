# Magnetic-probe status chip and terminal-marker clearance

The post-run viewport status is now a compact one-line chip. It retains the full probe explanation in its AccessKit status name; the Results probe panel continues to show the full visible explanation. Keeping only the title in the viewport bounds its maximum footprint to 260×40 logical pixels.

Placement uses the current camera, project geometry, saved terminal locations, and measured canvas bounds. The viewport helper projects the exact authored marker centers through the same f64-derived project display transform and camera matrix used for rendering and picking. A deterministic 16 px grid searches the viewport's middle band, avoids reserved lower-left scale/hint and lower-right orientation-widget regions, and requires clearance equal to the largest saved-marker outline plus a 24 px gap around each projected terminal center. The query retains marker centers up to the same outline-plus-gap distance outside the canvas, while `project_point_to_canvas` still requires finite coordinates, positive clip W, and valid clip depth. The largest saved-marker outline is: `1.35 × (7 px + 3 × 2.5 px) = 19.575 logical px` for four coincident point symbols. The title's one-line visual bounds are constrained to 260 px; the placement budget reserves 40 px of height.

If the first canvas layout has not arrived for a project with authored markers, the chip waits until the next layout refresh before appearing. If the viewport is too small or every candidate conflicts with a marker/fixed viewport control, only the viewport chip is omitted; the full probe status remains available in the Results probe panel. Marker-free V1 retains the prior upper-left location. The chip has no pointer handler and does not use GPUI `.occlude()`, preserving input pass-through.

## Validation

- `cargo +1.97.1 test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support magnetic_probe_panel_layout_tests`: **9 passed**. The 1000×700/1256×756 safe-slot case pans BatteryPositive into the previous notice footprint, verifies the marker diamond overlaps that candidate, then checks the chip relocates, the authored ID remains pickable, and design/run/ledger/sample/selection/camera state is preserved. The same-size dense +Z four-marker case finds no safe location, verifies the chip is omitted, confirms visible markers remain pickable, then opens Results and checks the full status explanation and state invariance.
- `cargo +1.97.1 test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support magnetic_probe_canvas_bounds_tests`: **3 passed**. The edge-clipped regression pans a valid-depth marker center to between −3 px and 0 px, confirms its 19.575 px outer diamond vertex crosses the 16 px inset, verifies the projection helper returns it, and checks the overlapping top-left chip candidate is rejected.
- Pure placement tests cover marker avoidance, the unchanged marker-free position, too-narrow/too-short bounds, and a supported-size layout where every candidate is occupied and the chip is omitted.
- Strict all-target Clippy with `-D warnings`: passed on final source.
- `cargo +1.97.1 fmt --all --check` and `git diff --check`: passed.
- Production debug build succeeded. The only source change afterward was an assertion inside a `#[cfg(test)]` test body; it does not alter the production binary.

TestPlatform does not initialize wgpu, so this validation checks the shared production projection/picking helpers and layout bounds, not compositor-level pointer dispatch. A fresh native Wayland critic should confirm safe-slot relocation and direct BatteryPositive selection at both sizes. The four-marker +Z fixture has no safe chip slot after marker-extent expansion, so verify that the chip stays absent and that Results retains the full explanation. The source test verifies the unchanged picker returns the same authored terminal IDs at each projected marker center, but it does not synthesize a live click through an overlaid chip.

## Source hashes for independent review

- `prototypes/workbench-ui/src/main.rs`: `351696bd216aaea6e7923faa4618917f1eb1a4f576dcf4444f3afaadd800f15a`
- `prototypes/workbench-ui/src/viewport.rs`: `19c2a7a7429aa21a714b9fafe64f870ff72c62a588a755355b36c404c32057c8`
