# Independent source review: exact-rational XYZ-to-route projection

## Reviewed source fingerprints

The review was performed against these exact contents:

| File | SHA-256 |
|---|---|
| `crates/geometry/src/lib.rs` | `a3105c7768dd7eb485cfe36f9c8e345e923702f64912f33768b09afbfe81652a` |
| `prototypes/workbench-ui/src/main.rs` | `e3bd5134cd31f2988b76464a4e1ed451905b43d95f31012f29a1d8c22cdc4f9c` |

No implementation files were edited during this review.

## Decision

**Not approved.** The exact-rational point calculation resolves the two earlier fraction-loss cases and the large midpoint cancellation case, but `nearest_point` computes the reported distance from the query to the rounded `Point3`. That can substantially overstate the true distance to the ideal centerline when rounding the projected coordinates moves the point by an amount comparable to the perpendicular offset.

## Blocking numerical finding: distance uses the rounded point

Independent reproduction through the public geometry API:

- Route: `(0, 0, 0) → (1e308, 1e308, 0)` m.
- Query: `(5e307, next_up(5e307), 0)` m.
- The route is valid; its segment length is finite.
- The exact projection is on `x = y` at fraction approximately `0.5`. The projected coordinates are halfway between adjacent representable values in this case and round to `(5e307, 5e307, 0)` m.
- Let `δ = next_up(5e307) - 5e307 = 9.97920154767359906e291 m`. The true perpendicular distance to `x = y` is `δ / sqrt(2) = 7.05636108518729139e291 m`.
- The API returns `9.97920154767359906e291 m`, because it calls `query.distance_to(nearest)` after rounding the projected coordinates. This is about 41% high.

The point itself is necessarily rounded to `f64`; the scalar distance can still be computed from the exact rational residual components before rounding, for example `(query_j * D - P_j) / D`, followed by `hypot`. The current result instead measures to the rounded point and labels it distance to the centerline. Add a reference test for this case and derive distance independently from the rounded display point.

The public nearest-route result and the Workbench result both expose this distance. This can affect the visible and accessible measurement output, so it blocks approval.

## Arithmetic review

The checked accumulator and coordinate code is substantially stronger than the previous scaled-dot implementation:

- The projection numerator expands `(query-start)·(end-start)` and the denominator expands `|end-start|²` from original binary64 coordinates. Separate positive/negative limbs preserve cancellation before sign and endpoint comparisons.
- Binary64 product terms begin at exponent `-2148`; the 66-limb base/range has ample headroom for the bounded three-axis degree-two sums and carry.
- The coordinate polynomial expands `start*D + (end-start)*N` without first rounding a coordinate difference. Triple significands are formed as a low product plus a high product, then combined into three limbs; the optional factor-of-two shift propagates adjacent-word carry. The 100-limb range covers the degree-three exponent range and the bounded sum carry.
- The integer ratio routine compares normalized magnitudes, forms a scaled numerator/denominator division, and rounds from the exact remainder using ties-to-even. The normal/subnormal boundary paths are consistent with the binary64 thresholds on inspection.
- Exact endpoint clamping occurs before constructing projected coordinates. Equal computed distances preserve the earliest segment because replacement uses strict `<`.

I found no additional accumulator, sign-expansion, or endpoint-clamp blocker in the reviewed source. The distance finding above remains sufficient to reject the source.

## Independent reproductions

A temporary client outside the repository confirmed these public API cases:

| Case | Observed result |
|---|---|
| Route `0 → 2^1023` m, query `2^-52` m | Public fraction rounds to `0`; nearest point and station are `2^-52` m; distance is zero. |
| Route `-1e308 → 1` m, query `next_down(1)` m | Public fraction rounds to `1`; nearest point equals the query; distance is zero. |
| Route `-8e307 → 8e307` m, query `1` m | Public fraction rounds to `0.5`; exact coordinate cancellation returns `1` m; distance is zero. |
| 3D route `(-2,3,5) → (6,-1,9)` m, query `(1,4,6)` m | Point `(0,2,6)` m, fraction `0.25`, distance `sqrt(5)` m, station `sqrt(6)` m. |
| Large diagonal with one-ULP perpendicular query offset | Distance is high by `sqrt(2)` because it is measured to the rounded projected point. |

The 3D and fraction-extreme outputs agree with independent analytical/rational references. These successes do not clear the distance blocker.

## UI source review

The `XYZ → route` mode is view-only and labels the target as an ideal saved centerline. The query fields have axis-specific accessible names/descriptions; both visible and accessible copy state that surface clearance, contact, and connectivity are not inferred. Query edits, mode changes, and source-route changes clear stale results. The measurement path does not mutate project revision/geometry, camera, run identity/status, reports, or energy ledger; compact/wide TestPlatform assertions cover these invariants.

Minor usability observation: visible result text says `Segment 0`, while the API/accessibility description explains that the index is zero-based. A one-based visible label or visible index explanation would be clearer and consistent with nearby route labels. This is not the approval blocker.
