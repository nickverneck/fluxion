# Manual XYZ compact-caveat fix: source review

## Verdict

**Approved.** The compact presentation is restricted to successful manual-coordinate measurements. It keeps the full manual target and distance explanation on the accessible status, and the regression checks the displayed result rows, viewport bounds, and design/run/energy invariance at both requested window sizes. No source blocker found.

Native Hyprland Wayland confirmation is still required to close backlog P2 #67; this source review does not replace that check.

## Review findings

- In `prototypes/workbench-ui/src/main.rs:23341-23348`, `compact_manual_result` matches only `Measured` with `ManualCoordinate` and no centerline path. Same-route measurements, cross-route measurements, invalid coordinate/target states, and unavailable states do not enter the compact branch.
- The presentation match at `:23230-23318` retains the saved-point same-route chord/path rows, the cross-route separation/caveat, and invalid/unavailable feedback. Only the successful manual-coordinate row uses the shorter visible `3D separation` label and `MANUAL_ROUTE_MEASUREMENT_VISIBLE_CAVEAT` (`:5728`), which states that distance cannot prove contact/connectivity for zero and nonzero results alike.
- `measurement_description` is built independently of the compact styling (`:23204-23229`). Both zero and nonzero manual results use `full_precision_manual_coordinate_measurement_description` (`:23412-23421`), which includes the full-precision distance, XYZ target, view-only/not-saved status, and the explicit zero-distance contact/connectivity caveat. The status continues to attach its label and description at `:23389-23394`; removing the visible heading does not remove the accessible label.
- The new TestPlatform regression at `:32595-32710` executes the Measure action at 1000×700 and 1256×756, sets the target to exact zero distance, invokes the same reveal helper that the native deferred callback uses, and asserts that both result rows fit wholly inside the Properties viewport. It checks the manual result identity/value, accessible explanation, and unchanged project revision/geometry, route selection/source point, camera, run ID/counter/status, ledger, reports, and immutable plot data. The adjacent existing interaction regression measures a nonzero 13 m target, verifies its manual-result semantics and accessible caveat, and then cycles through same-route and cross-route behavior (`:32858-32921`, `:32950-33035`).

The new accessibility-tree assertions use an `if let Some(tree)` guard. The source always supplies the accessible name and description, and the shared formatter handles zero and nonzero values; the reported TestPlatform run exercised these checks. Making tree availability a required assertion would make the accessibility regression stricter, but this does not block approval of the presentation fix.

## Scope limit

TestPlatform establishes logical element bounds and state preservation. It does not establish native Wayland layout, physical pointer behavior, or screen-reader speech. Preserve the original clipping capture as defect evidence and complete the fresh native retest before closing P2 #67.
