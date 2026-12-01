# Independent source and numerical review

## Scope

Reviewed the saved route vertex measurement implementation in `prototypes/workbench-ui/src/main.rs` and its implementation report. This was a source/test review; I did not launch the GUI, so visual layout and runtime assistive-technology behavior remain for the separate Wayland review.

## Findings

- **Coverage note, not a numerical defect:** the route-measurement tests cover an out-of-range target, but not an out-of-range source index or an unrepresentable measurement through `measure_route_vertices`. The helper checks both indices, maps `Point3::distance_to` errors, checks each accumulated path sum for finiteness, and validates the final `Meters`. The geometry crate separately tests non-finite coordinates, distance overflow, and polyline total-length overflow. A valid `Polyline3` cannot contain an unrepresentable segment or full-route sum, which limits construction of a failing subpath fixture through the public API.

## Verified behavior

- The action resolves the route from authoritative `ProjectGeometry` according to the selected outbound/return role and obtains the source index only when the saved route-point context is valid. `measure_route_vertices` reads `Polyline3::points()` as `Point3`/`Meters` values and calls the geometry crate's checked `distance_to`; it does not use viewport/render `f32` coordinates.
- Chord distance is the 3D Euclidean endpoint distance. Centerline distance sums `windows(2)` over the inclusive index range from `min(source, target)` to `max(source, target)`, so forward and reverse requests cover the same route segments. An equal source and target yields an empty segment range and exact zero for both results.
- The event handler reads the saved geometry and stores only a transient `RouteMeasurementNotice`, then notifies the UI. It does not apply or discard coordinate drafts or change project geometry, camera state, simulation state, or results.
- Target parsing accepts a trimmed one-based `usize` and rejects empty, malformed, zero, overflowing, and out-of-range values. Out-of-range source or target indices in the measurement helper return `PointOutOfRange`. Geometry errors and non-finite/unrepresentable path totals become visible unavailable feedback rather than fabricated values.
- Feedback is shown only when project revision, route role, and selected saved source index match. Opening a validated project increments the revision and clears the notice; applying a changed route clears it. Selecting another role or source hides the old context. Editing an unapplied coordinate draft does not change the measured saved geometry.
- Output labels identify 3D chord and centerline path distance, scope the operation to one saved route, and display SI meters. The 3–4–12 m reference gives 13 m chord and 17 m path; the test checks both directions and exact same-point zero. Its `8 × f64::EPSILON × max(|reference|, 1 m)` tolerance is suitably tight for these `hypot`/addition operations and is far below the six-decimal scientific display resolution at these reference magnitudes.
- The target field and Measure control have accessible names/descriptions, focus handles, visible focus styling, and sequential tab indices after local inspection. The status uses a live-region status role. Keyboard activation follows the same GPUI path as `Inspect local route`: both controls are focus-tracked `on_click` elements whose key handler only intercepts Tab. The workbench documents GPUI's synthesized Enter/Space click behavior at `main.rs:8109`, and the pinned GPUI 1.25.203 source tests Enter/Space activation for focused `on_click` elements (`elements/div.rs`, `keyboard_activation_fires_click_on_same_element`). Thus the measurement button does not need a second explicit activation handler, which could cause duplicate activation. The local UI test checks tab ordering but does not exercise this GPUI integration path.

## Validation

- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml same_route_measurement -- --nocapture` — passed (2 tests).
- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml route_measurement -- --nocapture` — passed (4 tests).
- `cargo clippy --manifest-path prototypes/workbench-ui/Cargo.toml --all-targets -- -D warnings` — passed.
