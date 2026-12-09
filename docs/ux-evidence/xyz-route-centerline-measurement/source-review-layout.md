# Independent source review — centerline result layout

## Reviewed revisions

The requested source fingerprints match exactly:

| File | SHA-256 | Git blob |
|---|---|---|
| `crates/geometry/src/lib.rs` | `3a2224e74d14cd24cec76bba48d22cbf6a4fd3609a4d9857a37ce24327c28c1e` | `f2bc187e88b1c408a1eb1cc9eb29bc223022293d` |
| `prototypes/workbench-ui/src/main.rs` | `8181f631deaa38bb71effff07a08b07d31a0e485720b287b5f00a517b6ee96f8` | `33068212a1b579910d74f3cc8fe2a9dbba4ca2d0` |

Geometry was already approved at the same source hash in [the exact-distance review](source-review-exact-distance.md). This review focuses on the Workbench layout changes after the native report found the numeric card clipped or overlapped.

## Layout and interaction findings

- **The result is pinned only in `XYZ → route`.** In `inspector_panel`, this mode appends the measurement card to the fixed route context after the query controls. Other measurement modes still put their result card in the scrollable Properties content and retain the existing scroll-reveal target.
- **The saved point context and route actions move into the scroll body only in this mode.** The XYZ branch places the saved point summary and Inspect/Edit actions in `scroll_route_context`; the non-XYZ branch retains them in the pinned context. This frees fixed space for the result while preserving those actions in the Properties content.
- **The card and its rows use the available panel width.** The card and result rows specify `w_full` and `min_w(0)`, allowing text to wrap within a narrow inspector. The test helper asserts the card is within the Properties panel and window, all result rows are inside the card, and the card does not overlap the measurement controls when those controls have bounds.
- **The compact result makes the segment convention clear.** Its visible secondary row says `Zero-based segment index`, followed by fraction and route station.
- **Full-precision detail includes the point-rounding caveat.** The result's accessible description states that the nearest point coordinates are rounded independently to `f64` and recomputing distance from those coordinates can differ. This caveat is available in the status description; it is not a separate line in the compact visual card.
- **The keyboard path remains coherent.** Activating the target-mode button to enter a coordinate mode focuses X and requests reveal of that field. Tab advances X → Y → Z → Measure. Measuring in centerline mode leaves the result in the pinned context, so it does not need a scroll reveal. The result is exposed as a polite live `Status` with the exact SI description.
- **The calculation remains view-only.** It reads the selected saved route and typed query. The view test compares project revision and geometry, selection and source point, camera, run identity and status, energy ledger, report count, and immutable plot-data identity before and after measuring; it finds no state mutation.

## Test coverage reviewed

The source contains coverage for the previously reported 1000×700 and 1256×756 layouts and both `Viewport` and `Results` views in `centerline_result_is_pinned_and_visible_without_scrolling_at_both_sizes_and_views`. It checks actual card, row, nearest-point, and caveat bounds against the window and Properties panel, checks row containment and control overlap, and checks displayed copy. `xyz_to_saved_centerline_measurement_is_reachable_view_only_and_precise` exercises keyboard entry, the expected 3-4-12 geometry result, state invariance, and query and selection invalidation. Existing route-inspector tests exercise the scrollable same-route and other non-centerline result path, including reveal and manual scrolling behavior. Mode-cycling tests verify that changing modes clears the prior result.

One narrow coverage gap remains: the new centerline-layout test does not directly assert that the saved point summary and Inspect/Edit actions have moved into the scroll body or that they remain reachable there. The source branch implements that placement directly, while existing tests cover the pinned summary/actions in the non-centerline path. A dedicated assertion for the conditional relocation would make regression coverage complete; I found no source-level behavior defect requiring a code change.

This was a source and test-code review. I did not run the test suite or a native UI session in this review; the fresh native critic pass is still required to confirm the rendered result after the fix.

## Status

**Approved at source level** for the fingerprints above, with the summary/action relocation coverage note. No source-level blocker found. Native visual acceptance remains pending.
