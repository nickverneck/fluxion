# Local route inspection implementation

The pinned Properties context for a saved routed point now includes a
view-only **Inspect local route** action. It is distinct from **Focus point**:
Focus point only changes the camera target and preserves orientation, zoom, and
framing; Inspect local route also fits the selected saved vertex's immediately
adjacent segment or segments.

The local view uses the same shared, normalized saved-route coordinates as the
renderer. Its framing radius is the largest Euclidean distance from the
selected vertex to one of its adjacent vertices. The camera fit function
places that radius inside the perspective frustum with its existing 12% safety
margin. The target becomes the selected vertex, camera orientation is
preserved, and zoom resets to 1.0 relative to that local fit.

Camera state now stores both the active framing radius and the immutable
whole-project fit radius/target. Inspect local route changes only the active
framing; **Fit scene** restores the original whole-route fit, and **Reset
view** reconstructs the whole-project camera. Pan distance scales by the
active-to-global radius ratio so panning remains proportional after local
inspection. The perspective near plane is reduced only when a close local fit
would otherwise place the selected target behind the fixed 0.05-unit near
plane; it remains at 0.05 for ordinary whole-scene framing.

The camera still uses an absolute f32 view transform, so there is a conservative
supported local scale. Inspection rejects a selected segment if the minimum
zoom camera offset is less than `4 * sqrt(3) * f32::EPSILON * max(1,
max_abs(target))`, which keeps the eye and target separated by several f32 ULPs
for every camera orientation. With the 45-degree FOV, 0.25 minimum zoom, and
the 2:1 aspect used by the guard, a target near `(0, 0.25, 0)` requires a
normalized adjacent radius of about `1.13e-6` for this ULP check. The separate
minimum near-plane rule raises the usable floor to about `5.46e-6` normalized
units at that aspect. These are view-space limits relative to the shared route
display extent, not physical length limits.
A scaled f32 norm keeps tiny nonzero segment deltas measurable so they are
rejected with an explanation instead of disappearing through squared-length
underflow. The rejected range is not silently reframed.

The action remains available during simulation because it changes only camera
state. Its accessible name identifies the saved route role and point. Its
description states that route geometry, simulation state, and results do not
change, and that Fit scene restores the full route. The button lives in the
pinned inspector context so it remains reachable when the rest of Properties
is scrolled. Unsupported local scales leave a persistent status message beside
the action. It matches the selected role, point index, and project revision;
moving to another point/role hides it, opening a replacement project invalidates
it, and a successful saved-route edit or inspection clears it. The status is a
polite accessibility live region.

## Validation

Pure camera tests cover both route roles, first/interior/last vertices, close
and far starting zoom, 1000×700 and 1256×756 aspect ratios, saved-neighbor
projection inside the viewport with a 2% edge margin, unchanged geometry,
preserved orientation/global fit bounds, pan scaling, invalid roles/indices,
and whole-route restoration after Fit scene. The adverse precision fixture has
global display extent 1 and a selected normalized vertex at `(0, 0.25, 0)` with
an adjacent `1e-30` segment on the zero-valued X axis. It verifies the accepted
f32 endpoints remain distinct, camera framing returns the ULP diagnostic before
mutation, and the saved project geometry is unchanged. A separate status-scope
test verifies persistence for the same point, hiding after role/index changes,
and invalidation after project replacement. The framing test also includes an
exact outbound/return crossing with different adjacent lengths and checks that
each selected role gets its own local radius while both target the same saved
coordinate. The camera action has no access to simulation state or results, so
they cannot be mutated by local inspection. Existing tests continue to check
that Focus point preserves zoom and fit bounds.

The full prototype suite passes **199/199** tests. Strict all-target Clippy,
build, formatting, and `git diff --check` pass. A fresh native Wayland review is
still required for button placement, keyboard focus, and dense-crossing
readability; no GUI was launched during implementation.

This remains a centerline-only route preview. Local inspection does not add
conductor diameter, component poses, terminals, or a measurement tool, and it
does not change the route or solver model.
