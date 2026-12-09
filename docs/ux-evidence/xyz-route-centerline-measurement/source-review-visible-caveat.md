# Independent source review — visible rounding caveat

## Reviewed source fingerprints

| File | SHA-256 |
|---|---|
| `crates/geometry/src/lib.rs` | `3a2224e74d14cd24cec76bba48d22cbf6a4fd3609a4d9857a37ce24327c28c1e` |
| `prototypes/workbench-ui/src/main.rs` | `7465f3527741cf7020cdd05aaa69697851a30002e83ce5cb0f116ae65621cef8` |

Both fingerprints matched the requested revisions. This review covers the final visible rounding caveat, its accessible description, and its layout assertions. The geometry implementation and centerline layout had already received separate source reviews.

## Findings

- The visible result card adds the caveat `Distance uses the ideal saved centerline; nearest XYZ is rounded to f64. No surface clearance, contact, or connectivity.` It is part of the existing centerline-result card, rather than a second card or row that would consume additional fixed panel space.
- The wording matches the measurement semantics. `Polyline3::nearest_point` computes the query-to-centerline distance from the exact projection residual before rounding projected coordinates to the public `f64` point. The compact result therefore correctly warns that nearest XYZ is rounded, while identifying the distance as an ideal saved-centerline measurement that says nothing about conductor surface clearance, contact, or connectivity.
- The status's full-precision accessible description remains coherent: it reports the `f64` SI query, nearest point, independently computed distance, segment index, fraction, and station, and explicitly says the nearest-point coordinates are rounded independently of the distance and recomputing the distance from them can differ.
- The new copy is scoped to `CenterlineMeasured` and `CenterlineUnavailable`. Existing point-to-point, same-route, cross-route, and terminal-anchor outcomes do not receive this centerline caveat. Their previous result and scroll paths remain in place; the route inspector's existing tests continue to exercise those paths.
- `xyz_to_saved_centerline_measurement_is_reachable_view_only_and_precise` asserts the caveat row is painted inside the result card for both 1000×700 and 1256×756 windows, in both Viewport and Results views. The copy assertion checks both the compact wording and the detailed rounding explanation. The test also retains the geometric 3-4-12 reference result and view-only state-invariance assertions.

## Independent validation

Ran the focused final-source layout/accessibility test:

```text
cargo test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support centerline_result_is_pinned_and_visible_without_scrolling_at_both_sizes_and_views -- --nocapture
```

Result: **1 passed, 0 failed**. The test covers 1000×700 and 1256×756 in both Viewport and Results views.

This was a source and TestPlatform review, not a second native visual session. Native rendering acceptance is covered by the separate Wayland retest evidence.

## Status

**Approved at source level** for the fingerprints above. No caveat accuracy, accessible-copy, layout, or non-centerline behavior blocker found.
