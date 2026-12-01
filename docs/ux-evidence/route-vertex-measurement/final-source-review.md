# Final independent source review: route-vertex measurement

## Scope

Fresh source and focused-test review of the saved route vertex measurement in `prototypes/workbench-ui/src/main.rs`, including the follow-up regression for an out-of-range source index. This review did not edit production code or launch the GUI; compact/wide layout and actual Wayland interaction remain for the separate UX critic.

## Findings

- **No source blocker found.** Measurement reads the selected route from authoritative `ProjectGeometry` and uses its saved `Polyline3`/`Point3` f64 SI coordinates. It never uses viewport f32 coordinates. Chord distance delegates to checked `Point3::distance_to`; path distance sums the inclusive subpath's adjacent segment lengths. The min/max index range makes reverse selections symmetric, and an identical source/target yields an empty sum and exact zero.
- Both source and target indices are bounds-checked by `measure_route_vertices`. The new `same_route_measurement_rejects_an_out_of_range_source_index` test directly covers source failure; the existing test covers target failure. UI target parsing accepts a trimmed one-based integer and rejects empty, malformed, zero, overflowing, and beyond-route inputs. Geometry failures and non-finite path accumulation map to visible unavailable feedback. Valid `Polyline3` construction already guarantees finite segment and total lengths, so an unrepresentable valid-route subpath is not constructible through the public API; the local guards remain appropriate defense in depth.
- The action reads saved geometry and stores only a transient result notice. It does not apply or discard the editable coordinate draft, change project geometry, camera, simulation, or results. Successful changed route edits clear the notice; its selector additionally scopes visibility to project revision, role, and source point. The displayed result identifies the previous attempted target, so editing target text alone does not misrepresent it as a new measurement.
- Output names both the 3D straight-line chord and same-route centerline path and prints SI meters. The independent route `(0,0,0) → (3,4,0) → (3,4,12)` m yields 13 m chord and 17 m path in both orders; same-point tests require exact zero. The declared `8 × f64::EPSILON × max(|reference|, 1 m)` tolerance is appropriate for these `hypot`/addition operations and much tighter than the six-digit scientific display precision at these reference magnitudes.
- The target field and Measure action expose accessible names/descriptions, focus tracking, visible focus, and sequential tab indices after Inspect local route; feedback has a Status role and live-region semantics. Enter in the field invokes the same measurement operation. The button relies on GPUI's focused `on_click` keyboard synthesis; pinned GPUI 1.25.203 source includes Enter/Space synthesis for focused clickable elements and a direct Enter activation test. The button's custom key handler intercepts Tab only, avoiding duplicate measurement activation. Automated tests check tab index ordering; actual assistive technology and runtime key interaction remain subject to Wayland review.

## Validation

- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml route_measurement -- --nocapture` — passed, 5 focused tests.
- `git diff --check` — passed.
- Previous implementation validation reports all 204 prototype tests, strict Clippy, build, and formatting passed after the source-index regression.

## Review boundary

This is a source/numerical review, not a visual sign-off. Verify the pinned inspector at 1000×700 and 1256×756, target entry, Measure activation, invalid-target feedback, and scrolling/visibility in the separate native Wayland review.
