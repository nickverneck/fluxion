# Independent source review — exact centerline distance

## Reviewed revisions

The reviewed source fingerprints match the implementation report:

| File | SHA-256 | Git blob |
|---|---|---|
| `crates/geometry/src/lib.rs` | `3a2224e74d14cd24cec76bba48d22cbf6a4fd3609a4d9857a37ce24327c28c1e` | `f2bc187e88b1c408a1eb1cc9eb29bc223022293d` |
| `prototypes/workbench-ui/src/main.rs` | `e3bd5134cd31f2988b76464a4e1ed451905b43d95f31012f29a1d8c22cdc4f9c` | `68a29b752977bce278f0dceb6b82a06755fbe897` |

This review supersedes neither historical non-approvals: `source-review-corrected.md` and `source-review-exact-rational.md` describe earlier hashes and the defects fixed by this revision.

## Review method

I traced the dot/norm and projected-coordinate expansions, checked the fixed-width product and quotient operations, and independently compiled a scratch client against the public geometry API. I also reran `cargo test -p electrocad-geometry` (29 passed).

The exact definitions are consistent:

- `N = (q-s)·(e-s)` and `D = |e-s|²` are expanded from the original finite binary64 coordinates, so dot signs and endpoint comparisons are not lost to rounded coordinate differences or product cancellation.
- For each coordinate, `P_k = s_k D + (e_k-s_k)N` is expanded into signed triple products without first rounding `e_k-s_k`. The residual `R_k = q_k D-P_k` is formed in the same accumulator before quotient conversion. Thus point coordinates and distance components are each rounded only after their own exact numerator has been accumulated.
- Endpoint clamps use exact comparisons of `N` with zero and `D`; ties retain the earliest segment because candidates replace the current best only on strict distance decrease.

The 66-limb accumulator covers two-factor products from exponent `-2148` through the summed high bits of the three-axis dot/norm expressions. The triple-product accumulator starts at exponent `-3222`; three binary64 significands fit in three words, including the doubled cross terms. The 100-limb array extends through exponent `3177`, comfortably above the maximum high bit of the projected-coordinate and residual sums. Shifted-word addition propagates carries, signed sums are merged by exchanging positive and negative limbs, and subtraction is used only after magnitude ordering.

`rounded_integer_ratio_to_f64` locates the exact ratio exponent by comparing aligned integer magnitudes, scales either to a 53-bit normal significand or to `2^-1074` subnormal units, performs bitwise quotient extraction, and rounds from the exact remainder with ties-to-even. The sign is applied after rounding the magnitude. The shifts used by projection coordinates, residuals, and fractions remain within the 100-limb bound for the documented finite input domain. The scaled ratio used only for route station retains the exponent when the public fraction underflows; its relative error bound and subnormal behavior are documented in the implementation report.

No arithmetic blocker was found in the signed polynomial terms, product construction, carries, quotient/remainder rounding, endpoint handling, or finite-distance candidate policy.

## Independent references

The scratch public-API run reproduced:

- Route `0 → 2^1023 m`, query `2^-52 m`: public fraction `0`, nearest point and station `2^-52 m`, distance `0`.
- Route `-1e308 → 1 m`, query `next_down(1) m`: public fraction `1`, nearest point equals the query, distance `0`.
- Route `-8e307 → 8e307 m`, query `1 m`: public fraction `0.5`, nearest point `1 m`, distance `0`.
- Route `(0,0,0) → (1e308,1e308,0) m`, query `(5e307,next_up(5e307),0) m`: distance `7.05636108518729250e291 m`, against the independent `Δ/√2` reference `7.05636108518729139e291 m`. Measuring to the rounded point would report the full ULP `9.97920154767359906e291 m`.
- The `(5,2.5,12) m` query against `(0,0,0) → (4,-3,0) m` returns `(2,-1.5,0) m`, `13 m`, fraction `0.5`, station `2.5 m`.
- A route with a constant coordinate at `f64::MAX` returns that finite coordinate through the rational conversion path.

The rounded point may not reproduce the exact residual distance if a caller recomputes distance from the returned `Point3` at extreme scales. The API and implementation evidence describe distance as distance to the ideal centerline; a short API-doc sentence explaining that point coordinates are rounded independently would make this relationship clearer.

## UI source review

The `XYZ → route` mode reads the selected saved route and temporary SI query. Changing the query, mode, or selected source role clears the result. The result remains view-only and does not change project geometry/revision, camera, simulation run, reports, or ledger. Visible and accessible descriptions identify ideal centerline distance and state that they do not report conductor surface clearance, physical contact, or connectivity. Compact/wide TestPlatform assertions cover mode cycling, focus and typed input, result/caveat visibility, invalidation, and state invariance.

One non-blocking wording improvement remains: the compact result says `Segment 0`, while other route segment labels in the Workbench are one-based. The accessible description calls this a zero-based index. Consider labeling the visible value explicitly as `zero-based segment 0` or displaying the one-based segment number while retaining the zero-based API detail in the accessible description.

This is source review only; native Wayland interaction and visual layout have not been reviewed here.

## Status

**Approved at source level** for the exact fingerprints above. The earlier two non-approvals remain as historical evidence for defects corrected here. Native Workbench UX review is still required before accepting the slice.
