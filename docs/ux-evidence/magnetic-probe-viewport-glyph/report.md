# Magnetic probe viewport glyph implementation

## Status badge spacing follow-up (2026-12-05)

The status card's viewport-local top offset is now 90 px, placing it below the wrapped routed-geometry badge. The TestPlatform regression passes at both 1000×700 and 1256×756: the measured gaps are 9.5 px and 29 px, and the status does not intersect the camera controls. It also checks the accessible name and explanation when TestPlatform provides an accessibility tree and continues to verify that rendering leaves project, result, ledger, sample, selection, and camera state unchanged.

P2 #36 is complete. The source change moved the status below the routed-geometry badge; fresh native Wayland retesting at 1000×700 and 1256×756 confirmed that the heading and body are clear and route picking still works through the card. See the [status badge spacing implementation note](status-badge-layout-fix.md) for exact pre/post TestPlatform bounds and the [native post-fix retest](wayland-critic/status-layout-retest/report.md) for captured bounds and screenshots.

## Implemented

The routed viewport can now draw a view-only observation marker and a magnetic-field direction arrow when the current Results probe has a valid, finite, nonzero field sample. It consumes the same cached `MagneticProbePreviewStatus` used by Results, including the currently selected retained `StepReport`, the user-entered SI coordinates, and the two explicitly selected route directions. It does not resample the field or infer route connectivity.

When the GPU paint callback measures canvas bounds different from the bounds used by the current render, it stores the measured bounds and defers one `WeakEntity<Workbench>` notification through `GpuCanvasContext::cx()`. The next Workbench render recomputes the accessible status and captured glyph with those bounds. Equal consecutive bounds do not schedule another notification. The resize regression uses the source-review fixture and checks wide Ready → compact OutsideFraming → wide Ready, along with the stable-frame notification count. Direct-wgpu native Wayland review passed; see the [initial review](wayland-critic/report.md) and [post-layout-fix retest](wayland-critic/status-layout-retest/report.md).

The probe point stays in f64 meters through translation by the route display origin and division by the shared route display extent. The conversion to f32 occurs only after finite and range checks. The point must lie inside the routed scene bounds, and the point plus the complete arrow must project inside the current camera frustum. Failing either check hides the glyph and presents an outside-framing status. A missing canvas frame also hides the glyph with a visible status. The overlay never changes camera state or project/result data.

The arrow follows the sampled `MagneticField` X/Y/Z vector in the existing conventional right-handed coordinates. Its length is fixed at 0.20 normalized route-display units, with a world-space arrowhead; it does not encode field magnitude. The pixel-sized observation marker uses a contrasting outlined diamond. Visible and accessible status copy says the arrow length is fixed and illustrative and that Results shows |B| in teslas. The glyph vertices are appended only to the routed centerline draw; they do not enter route picking.

No glyph is produced for missing geometry or report, missing route directions, invalid probe coordinates, sampler errors such as an on-wire singularity, non-finite/unrepresentable field magnitude or display coordinates, zero field, or out-of-framing points/arrows. The viewport status is an AccessKit `Status` and is visible beside the viewport content. The Results probe and |B| value remain available in Results.

## Validation results

- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml`: **310 passed**, including `magnetic_probe_canvas_bounds_tests::changed_canvas_bounds_schedule_one_refresh_and_recompute_probe_framing`.
- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support`: **352 passed**, including `magnetic_probe_panel_layout_tests::viewport_magnetic_probe_gate_is_accessible_and_view_only`.
- `cargo clippy --manifest-path prototypes/workbench-ui/Cargo.toml --all-targets --features gpui-test-support -- -D warnings`: passed.
- `cargo check --manifest-path prototypes/workbench-ui/Cargo.toml`: passed.
- `cargo build --manifest-path prototypes/workbench-ui/Cargo.toml`: passed.
- `cargo fmt --manifest-path prototypes/workbench-ui/Cargo.toml -- --check`: passed.
- `git diff --check`: passed.

Focused viewport tests independently check that the source-bounds center transforms to display origin for ordinary and 1e12-meter translated geometry (1e-6 display-unit tolerance for f32 conversion), reject non-finite and f32-unrepresentable probe transforms and invalid/overflowing fields, suppress zero field, and preserve all six cardinal directions plus a non-cardinal direction. Direction comparisons use 1e-6 absolute tolerance for f32 display vectors. The sign-reversal check confirms the arrow tip vector changes sign, and repeated probes under default, snapped, and orbited cameras confirm that camera motion does not rotate the world-space XYZ direction. Outside-scene and panned-out-of-frustum cases return no glyph.

The resize regression independently exercises the same bounds-change signal used by the paint callback: wide bounds schedule once, an unchanged wide frame schedules zero additional notifications, changed compact bounds schedule once, an unchanged compact frame schedules zero additional notifications, and the reverse wide change schedules once. With the source-review geometry, display-origin probe, +X field, and 79-pixel pan, status is Ready at 1256×756, OutsideFraming at 1000×700, and Ready again after returning to 1256×756.

The TestPlatform regression checks the visible ready status and its fixed-length/tesla copy, then checks missing route directions, singular sampling, and NaN probe coordinates produce visible no-glyph statuses. It snapshots project/design, model config, route geometry, run/report values, energy ledger/residual, selected sample, role selection, and camera state around rendering. TestPlatform does not initialize a wgpu device and this regression does not claim to render or visually validate the arrow.

## Native review results

Fresh direct-wgpu reviews at native Wayland 1000×700 and 1256×756 verified the marker against route centerlines, +By direction and reversal, world-space orientation under camera snap/orbit, coordinate/sample refresh, singular no-glyph behavior, accessible fixed-length copy, route picking through the status card, unchanged project/run/sample/ledger/camera state, and settled wide/compact framing transitions. The first review found the status heading overlapped the route badge by about 13 px; the status card was moved to viewport-local top=90 px. A fresh post-fix review verified the complete heading and body, positive badge clearance, AT-SPI status text, route picking beneath the card at both sizes, and the compact singular no-glyph state. P2 #36 and P3 #10 are complete. See the [initial native glyph review](wayland-critic/report.md) and [post-fix status-layout retest with evidence](wayland-critic/status-layout-retest/report.md). TestPlatform remains headless evidence and is not treated as a substitute for these wgpu checks.

## Model and display limits

The direction still comes from the Results-side analytical sample: the selected report current treated as steady, ideal zero-radius filament routes in vacuum, with user-selected direction relative to stored vertices. Terminal connectivity is not inferred; induction, transient Maxwell effects, conductor radius, and magnetic energy accounting are not modeled. The routed viewport still renders route centerlines rather than conductor solids. The normalized display-space arrow is a qualitative direction aid only; it is not a length or |B| scale.
