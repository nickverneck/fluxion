# XYZ-to-route-centerline source review

## Verdict

**Not approved.** The source hashes match the reviewed snapshot, but the
nearest-point projection can return the wrong endpoint and route station when
two large, nearly cancelling dot-product terms round to the same scaled
product. The distance can still be finite, so this failure is presented as a
valid measurement.

## Exact reviewed sources

| File | SHA-256 | Result |
|---|---|---|
| `crates/geometry/src/lib.rs` | `8c123b6a3fc5be056e9b067c05648150bed6f179f51c1df1b02c5d76ba473d0f` | Blocked by projection error below |
| `prototypes/workbench-ui/src/main.rs` | `e3bd5134cd31f2988b76464a4e1ed451905b43d95f31012f29a1d8c22cdc4f9c` | UI flow is view-only; consumes the incorrect geometry result without detecting it |

## Blocking numerical reproduction

Using exact binary-rational arithmetic for the input `f64`s:

- Route: `(0, 0, 0) m` to `(next_down(1), 1, 0) m`.
- Query: `(1e308, -next_down(1e308), 0) m`.
- The exact projection numerator is positive. The exact unclamped fraction is approximately `4.428086424547817e291`, so the clamped nearest point is the route endpoint and the station is approximately `1.41421356237309492 m`.
- Current result: route start `(0, 0, 0) m`, fraction `0`, station `0 m`. The reported distance is still finite at approximately `1.41421356237309493e308 m`.

`Scaled::multiply` rounds each product to one `f64` mantissa. In this case,
the two opposing products become identical mantissas and `scaled_sum` cancels
them to zero. The compensation only applies to summation; it cannot recover
the residual already discarded by product rounding. The residual's sign should
clamp the projection to the opposite endpoint, making the point and station
wrong by about 1.414 m.

This is distinct from an exactly equal `+A` and `-A` pair followed by a tiny
third term that falls below the exponent-alignment range. That case can also
lose the residual, but its absolute point displacement is bounded to the
sub-femtometer scale for finite `f64` coordinates. The near-equal product case
above is materially wrong and blocks approval.

### Safe resolution boundary

Either preserve product residuals (for example, with an error-free two-product
expansion combined with scaled summation), or detect when the dot product is
within a conservative product-and-sum error bound and return an explicit
indeterminate-projection error. Do not return a plausible endpoint in that
case. If an indeterminate projection becomes a UI outcome, its message must
explain projection ambiguity; the existing “no representable finite distance”
wording would be inaccurate.

## Workbench review

The new mode is reachable in the existing cycle, the three XYZ controls have
separate axis labels and keyboard focus, and the TestPlatform coverage checks
Tab/Enter use in compact and wide layouts. Coordinate edits and mode changes
clear the result; selecting the other source route clears it as well. The
measurement reads the selected saved route, keeps XYZ view-only, and the
regression test compares project revision/geometry, selection, camera, run
identity/status, report count, energy ledger, and retained plot-data identity
before and after measurement. Visible and accessible copy states that the
result is ideal saved-centerline distance and does not report surface
clearance, contact, or connectivity.

Full-precision query, nearest-point, distance, fraction, and station values are
present in the result's accessibility description. The visible card is
compact: metric-formatted distance/station and a six-decimal fraction. If
“full precision” is required for sighted users as well as assistive technology,
the current source does not provide a visible exact-value detail or copy path.

## Independent validation

- `cargo test -p electrocad-geometry`: 18 passed.
- `cargo test --workspace`: passed (322 tests).
- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support`: 458 passed.
- Strict geometry and prototype Clippy: passed.
- Workspace and prototype formatting checks: passed.
- `git diff --check`: passed.

The tests validate ordinary reference cases and the UI flow but do not cover
the opposing near-equal product reproduction above.
