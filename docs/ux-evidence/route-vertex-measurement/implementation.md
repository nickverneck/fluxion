# Saved route vertex measurement

## Delivered behavior

The pinned selected-point context now includes a read-only measurement control. It measures from the selected **saved** Outbound or Return vertex to a one-based target point on that same saved route. The result names both distances:

- **Chord distance (3D straight line)** is the Euclidean distance between the two saved `Point3` coordinates.
- **Centerline path distance** is the sum of the saved polyline segments between those point indices, regardless of selection order.

The result is shown in SI meters with six digits after the decimal in scientific notation. A source and target at the same vertex report zero for both distances. Input errors and unavailable finite measurements remain visible until another measurement is requested or the saved source context changes.

The input and Measure button follow the pinned `Inspect local route` action in keyboard tab order. The selected-point summary and local-inspection action remain above the measurement controls. At the 1000×700 compact target, the target field flexes to available inspector width while Measure keeps its intrinsic width; at 1256×756 it uses the same single-row control. No additional point table or expanded route data is introduced into the pinned area.

## Data and state boundaries

Measurements use only `ProjectGeometry`'s authoritative f64 SI coordinates and `Polyline3` segment lengths. They do not use renderer `f32` coordinates, infer conductor diameter, or depend on the current camera projection. The route's existing `Point3::distance_to` helper checks finite representability; the measurement helper also checks the accumulated subpath sum before constructing a `Meters` value.

The action reads the saved geometry and the selected source index. It does not apply, discard, or edit a route draft and does not modify the camera, model, simulation state, or results. The target parser accepts a one-based integer only and rejects empty, malformed, zero, overflowing, and out-of-range text with visible feedback.

Feedback is keyed by project revision, conductor role, and selected source index. Opening a new project, applying a route edit, selecting a different conductor, or selecting a different source vertex hides feedback from the earlier context. Editing the target text alone does not erase the last attempt; its status names the target that was measured or rejected.

## Numerical validation

The independent reference route is `(0,0,0) → (3,4,0) → (3,4,12)` meters. Its segments are 5 m and 12 m, so its centerline path is 17 m; its endpoint chord is `sqrt(3²+4²+12²) = 13 m`. Tests cover forward and reversed selection, same-point zero, independently out-of-range source and target indices, one-based target parsing, and feedback scoping.

The numeric comparisons use `8 × f64::EPSILON × max(|reference|, 1 m)`. This allows the rounded `hypot` and addition operations while remaining much tighter than the displayed precision. The route measurement propagates geometry errors and explicitly rejects non-finite path accumulation. The geometry crate separately tests that `Point3::distance_to` rejects overflowing coordinate subtraction (`point_distance_rejects_overflowing_coordinate_subtraction`) and that `Polyline3` rejects unrepresentable segment and accumulated lengths (`polyline_rejects_unrepresentable_segment_length`, `polyline_rejects_overflowing_total_length`).

A valid saved `Polyline3` has a finite full-route length and nonnegative segments. Any selected centerline subpath is a subset of those validated segments, so its sum is bounded by the already finite full-route sum. An endpoint chord is bounded by that path length; a segment whose own distance cannot be represented cannot enter a `Polyline3`. Thus overflow is not constructible through valid saved-route input, but the measurement helper retains finite-distance and finite-sum guards and reports propagated geometry errors if those upstream invariants change.

## Layout and accessibility review

The controls are in the pinned inspector context, so route-point selection and `Inspect local route` do not depend on scrolling the property editor. Both measurement controls have stable focus handles, visible focus styling, accessible names and descriptions, and a sequential tab position after local inspection. Measurement feedback uses a status role and live-region semantics. The output labels distinguish the direct chord from the along-centerline path and state that the scope is the same saved route.

The prototype GUI was not launched for this implementation task. The compact and wide sizes are represented by the existing responsive workbench layout and are queued for the independent Wayland critic's visual pass.

## Validation commands

Run from the repository root:

```sh
cargo fmt --manifest-path prototypes/workbench-ui/Cargo.toml -- --check
cargo test --manifest-path prototypes/workbench-ui/Cargo.toml --no-fail-fast
cargo clippy --manifest-path prototypes/workbench-ui/Cargo.toml --all-targets -- -D warnings
cargo build --manifest-path prototypes/workbench-ui/Cargo.toml
```

Latest local run: the prototype suite passed **204 tests**, strict Clippy passed with warnings denied, the prototype built successfully, formatting check passed, and `git diff --check` passed. The GUI was not launched for this source follow-up.
