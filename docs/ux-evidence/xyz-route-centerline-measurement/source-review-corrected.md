# Independent source review: XYZ to saved route centerline

## Decision

**Not approved.** The previously reviewed near-cancellation defect is corrected on these hashes: exact projection dot products and endpoint comparisons retain their sign and magnitude through cancellation. However, an interior fraction that rounds to zero can make the returned nearest point, distance, and route station wrong even though those quantities are representable as `f64`.

## Reviewed source fingerprints

| File | SHA-256 |
|---|---|
| `crates/geometry/src/lib.rs` | `65b7bdc30ab4dd4a0d3e7ae69539c8ca9658f6048c367bf7d93e76cbecee3f93` |
| `prototypes/workbench-ui/src/main.rs` | `e3bd5134cd31f2988b76464a4e1ed451905b43d95f31012f29a1d8c22cdc4f9c` |

The source hashes matched before review. No implementation files were changed by this review.

## Blocker: subnormal fraction is reused for geometry

At `crates/geometry/src/lib.rs:239-250`, `Scaled::ratio` rounds the exact interior parameter to `f64`. `projection_fraction` returns that `f64` at lines 514-517, then `nearest_point` uses it for interpolation and station accumulation.

Independent reproduction with the public geometry API:

- Route: `(0, 0, 0) m` to `(2^1023, 0, 0) m`.
- Query: `(2^-52, 0, 0) m`.
- Exact projection fraction: `(2^-52)/(2^1023) = 2^-1075`, exactly halfway between zero and the smallest positive `f64` subnormal. Round-to-nearest, ties-to-even gives `0`.
- Exact nearest point is the query itself, so distance is `0 m` and route station is `2^-52 m`.
- Actual API result: fraction `0`, point x=`0`, distance=`2.220446049250313e-16 m`, station=`0 m`.

I confirmed the result with a separate temporary client against the reviewed source. All inputs, segment length, nearest point, distance, and station are finite and representable. This is not merely an unrepresentable fraction: reusing its rounded value discards a representable displacement when multiplied by a very large segment.

The public `fraction() -> f64` may necessarily round to zero for this case. The other result fields must be computed from a retained scaled ratio (or an equivalent robust projection representation), rather than from that rounded public fraction. Add the reproduction as a regression test and cover both point/station recovery and distance selection.

## Arithmetic review otherwise

The correction's exact dot expansion is algebraically sound: `(q-s)·(e-s) = q·e - q·s - s·e + s·s`; the denominator expansion is `|e-s|² = e·e - 2e·s + s·s`. Each input binary64 coordinate is decomposed without first rounding its differences. Positive and negative terms are accumulated separately, and the 66-limb range covers products from exponent `-2148` and the documented summed high range. Word splitting, carry/borrow propagation, exact sign comparison, endpoint clamps, and ties-to-even normalization were consistent on inspection. The reviewed near-cancellation regression returns the endpoint rather than the start.

The ratio of rounded normalized magnitudes has small relative rounding error for normal interior parameters. Its underflow behavior is the blocker above because the rounded parameter is also used to construct other, representable outputs.

## Workbench source review

The new mode is view-only and queries the selected saved route. Query edits and mode changes clear the notice; source-route selection, route vertex edits/topology changes, and project loads also clear or invalidate it. The notice context checks project revision, role, source point, target mode/role, query text, and terminal selection. The input parser rejects non-finite values. UI result copy identifies the saved centerline and states that it does not report conductor surface clearance, contact, or connectivity. Measurement does not modify the saved model or simulation state in the inspected action path. TestPlatform coverage checks invalidation and state invariance.

Minor usability observation: compact visible output says `Segment 0`, while only the accessible detail explicitly calls the index zero-based. Consider `Segment index 0` or a one-based visible segment label. This is not an approval blocker; verify with the native critic.

## Validation evidence considered

The implementer reports final-hash validation: geometry tests 22/22, workspace tests 326 passed, Workbench TestPlatform 458/458, strict geometry and prototype Clippy, both release builds, formatting checks, and `git diff --check`. The independent temporary client reproduced the blocker above. These passing tests do not cover its subnormal-ratio geometry case.
