# XYZ-to-route-centerline measurement implementation

## Scope

This implementation adds a headless closest-point query to `electrocad-geometry`
and a view-only Workbench mode that measures a typed SI XYZ coordinate to the
selected saved route centerline. It does not add renderer coordinates, a
viewport marker, project schema fields, simulation physics, conductor surface
clearance, contact detection, or connectivity inference.

`Polyline3::nearest_point` returns a `NearestPointOnPolyline3` containing the
nearest SI `Point3`, typed `Meters` distance, zero-based segment index, segment
fraction in `[0, 1]`, and typed route station. Projection dot products use
an exact fixed-width binary accumulator. The dot numerator is expanded from
the original coordinate products as
`(q - s) · (e - s) = qe - qs - se + s²`; neither coordinate difference is
rounded before cancellation is resolved. The segment norm is accumulated as
`|e - s|² = e² - 2es + s²`. Positive and negative products are accumulated
separately, making the sign and endpoint comparisons exact for finite binary64
input coordinates. A 66-limb accumulator spans product weights from `2^-2148`
through `2^2075`; each individual product's highest bit is at most exponent
2047, and summing at most twelve same-sign terms raises that to at most 2051.
The accumulator is scoped to these 3D projection expressions. Projected
coordinates use the exact rational numerator
`start[k] * D + (end[k] - start[k]) * N`, expanded into exact signed triple
products of the original binary64 coordinates. A separate 100-limb accumulator
covers triple-product weights from `2^-3222` through `2^3177`; the 33 signed
terms have a highest set bit no greater than exponent 3077 after coefficients
and carry. The signed coordinate numerator is divided by the exact segment
norm with integer quotient/remainder arithmetic; the result is rounded once to
binary64 using round-to-nearest, ties-to-even. This resolves cancellation before
conversion, including cases where the public fraction rounds to 0, 0.5, or 1
while the projected coordinate remains distinguishable. The public fraction
also uses exact quotient/remainder rounding. Interior distance components use
the exact rational residual `(query[k] * D - P[k]) / D`, accumulated before
rounding and combined with `hypot`; this avoids measuring to the rounded
projected `Point3`. Endpoint-clamped cases measure directly to the selected
endpoint. Route station uses a scaled fraction formed from normalized 53-bit
numerator and denominator magnitudes, then multiplies by the `f64` segment
length and adds the preceding `f64` station. Each normalized magnitude
conversion and quotient contributes less than `4 × 2^-53` relative fraction
error; multiplication and accumulated station rounding keep a normal finite
station result below an `8 × 2^-53` relative arithmetic bound. Subnormal
output uses round-to-nearest, ties-to-even. The scaled representation
preserves a station increment even when the public fraction itself underflows
to zero. Each segment is considered in saved order. Exactly equal computed
`f64` distances retain the lowest segment index. An unrepresentable candidate
is skipped so a later finite candidate can win; the query returns
`UnrepresentableDistance` only if no candidate has a finite reportable
distance.

The Workbench exposes this as `XYZ → route`. The XYZ inputs remain temporary
view state and are not saved. The visible result shows centerline distance,
nearest XYZ point, the explicitly zero-based segment index, fraction, route
station, and the ideal-centerline caveat. The visible caveat also says that
distance uses the ideal saved centerline and nearest XYZ is rounded to f64.
The exact accessible detail includes
round-trip f64 SI query and nearest-point coordinates, distance, fraction, and
station; it states that nearest-point coordinates are rounded to f64
independently of centerline distance, so recomputing distance from those
rounded coordinates can differ. Editing XYZ, changing target mode, or
selecting another source route clears the prior result. Measurement preserves
saved design, camera, simulation reports, run identity, and energy ledger.

The result card is rendered directly below the pinned measurement controls in
the fixed inspector context. While `XYZ → route` is active, the saved-point
summary and Inspect/Edit actions move into scrollable Properties, leaving room
for the query and result at compact and wide window sizes. Other measurement
modes retain the existing pinned summary/actions and scrollable-result layout.
The hierarchy continues to identify the selected route, and no UI state is
added to the project or simulation model.

## Numerical references

The 3-4-12 m reference projects query `(5, 2.5, 12) m` onto the segment from
`(0, 0, 0) m` to `(4, -3, 0) m`. Its projection is `(2, -1.5, 0) m`, at
fraction `0.5` and station `2.5 m`; the perpendicular vector `(3, 4, 12) m`
has length `13 m`. Reference comparisons allow eight f64 epsilons scaled by
`max(|expected|, 1)` to cover projection and `hypot` rounding while remaining
well below displayed engineering precision.

Geometry tests also cover both endpoint clamps, an exact right-angle tie,
reversal and route-station direction, translation invariance, multi-segment
station accumulation, and an extreme route where an earlier unrepresentable
candidate must not hide a later representable one. Three dynamic-range
regressions cover a fraction at the zero/minimum-subnormal tie on a `2^1023 m`
segment, a fraction that rounds to one while the nearest point remains one ulp
before the endpoint, and a `0.5 + 6.25e-309` fraction whose projection is a
representable 1 m offset on a 1.6e308 m segment. An independent 3D rational
reference and extreme `f64` conversion controls validate the triple-product
expansion and quotient/remainder rounding. A large diagonal with a one-ULP
perpendicular offset checks that centerline distance uses the exact residual:
for route `(0, 0, 0) → (1e308, 1e308, 0)` m and query
`(5e307, next_up(5e307), 0)` m, the reference distance is the coordinate ULP
divided by `sqrt(2)`, not the full ULP distance to the rounded projected point.
An exact-on-line large-segment control verifies zero residual distance. The reviewed regression
uses route `(0, 0, 0) → (next_down(1), 1, 0)` m and query
`(1e308, -next_down(1e308), 0)` m. Its exact positive dot numerator is about
`8.856e291 m²`, so the fraction is 1, the nearest point is the route endpoint,
and the station is the route length; the query-to-endpoint distance remains
finite. Further references cover exact orthogonal cancellation, an interior
near-cancellation with `t = 2^-54`, a large finite route whose exact dot/norm
products exceed the `f64` range, and minimum-subnormal products at exponent
`-2148` whose ratio is 0.5. Non-finite point creation and a query for which all
candidate distances exceed f64 range are rejected.

## Validation

The visible-rounding follow-up incorporates that clarification into the
existing caveat row, preserving the surface-clearance/contact/connectivity
warning. The compact/wide TestPlatform check requires its nonzero bounds inside
the card, Properties panel, and window in both central views. The focused
four-size/view TestPlatform case and all 458 Workbench TestPlatform tests pass;
strict prototype Clippy, the prototype release build, formatting, and diff
checks pass. Workbench source SHA-256:
`7465f3527741cf7020cdd05aaa69697851a30002e83ce5cb0f116ae65621cef8`.
Fresh exact-rational geometry, layout, and visible-copy source reviews passed.
The native Hyprland retest at 1000×700 and 1256×756 confirmed the complete card
and visible caveat in both Viewport and Results, keyboard entry and invalidation,
summary/action reachability, and unchanged one-hour run and energy ledger. See
[source review](source-review-exact-distance.md), [layout review](source-review-layout.md),
[visible-copy review](source-review-visible-caveat.md), [initial native critique](wayland-critic.md),
[layout retest](wayland-retest.md), and [visible-caveat retest](wayland-visible-caveat-retest.md).

- `cargo test -p electrocad-geometry`: 29 passed.
- `cargo test --workspace`: 336 passed.
- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support`: 458 passed.
- `cargo clippy -p electrocad-geometry --all-targets -- -D warnings`: passed.
- `cargo clippy --manifest-path prototypes/workbench-ui/Cargo.toml --all-targets --features gpui-test-support -- -D warnings`: passed.
- `cargo build --workspace --release`: passed.
- `cargo build --manifest-path prototypes/workbench-ui/Cargo.toml --release`: passed.
- Workspace and prototype `cargo fmt --check` commands: passed.
- `git diff --check`: passed.

Workspace-wide strict Clippy was also attempted and stopped on an unrelated
existing `clippy::excessive_precision` diagnostic in
`crates/circuit/src/lib.rs:5572`; that file is outside this implementation.

The compact/wide TestPlatform regression verifies mode cycling, keyboard focus
and Tab/Enter input, the analytical result, accessible full-precision values,
visible distance/nearest-point/index/fraction/station/caveat text, invalidation
after query edits and source-route changes, and unchanged project/run/ledger
state. A layout regression checks that each visible result row has nonzero
bounds within the Properties panel and window, and that the card does not
overlap the Inspect/Edit actions, target-mode control, XYZ fields, or Measure
button at 1000×700 and 1256×756 in both Viewport and Results views. It also
checks that Properties scrolling does not move the pinned result and that
resize preserves the view-only state. The exact-rational source review independently checked projection, point,
and distance residual arithmetic; the layout and visible-copy reviews passed.
The first native critique found the result hidden at both sizes; the layout fix
was then verified at both sizes and both central views. A final Wayland pass
confirmed the visible rounding caveat, invalidation, summary/action reachability,
and unchanged 3600-report run and ledger. Earlier source reports retain the
initial numerical blockers as historical evidence; the approved report is
[source-review-exact-distance.md](source-review-exact-distance.md). Native
evidence is in [wayland-retest.md](wayland-retest.md) and
[wayland-visible-caveat-retest.md](wayland-visible-caveat-retest.md).

## Exact source fingerprints

This work is based on repository revision
`061d81afe605ab6362d3595eddac235e60c581d6`. The final changed-source file
contents are identified by these SHA-256 hashes and Git blob object IDs:

| File | SHA-256 | Git blob object ID |
|---|---|---|
| `crates/geometry/src/lib.rs` | `3a2224e74d14cd24cec76bba48d22cbf6a4fd3609a4d9857a37ce24327c28c1e` | `f2bc187e88b1c408a1eb1cc9eb29bc223022293d` |
| `prototypes/workbench-ui/src/main.rs` | `7465f3527741cf7020cdd05aaa69697851a30002e83ce5cb0f116ae65621cef8` | `a8ab4a6ca64155fef5a2f8ffa7bdcde9d3d262cf` |
