# Typed MNA residual acceptance: design review

## Scope and current behavior

The production DC and transient solvers currently compute standard componentwise backward error on the original SI equations and reject a result when the dimensionless maximum exceeds `1e-12`. For each row,

```text
eta_i = |b_i - (A x)_i| / (|b_i| + sum_j |A_ij x_j|)
```

The denominator-zero case is accepted only when the residual is exactly zero. This is intentionally a relative equation-fit metric. It is not a forward-error bound. The single helper in `crates/circuit/src/lib.rs` accepts only a dimension and raw coordinate entries/RHS/solution, so it has no row-unit metadata. `DcSolution` and `TransientSample` expose the maximum eta, not per-row physical residuals.

The MNA assembly does have enough provenance to label rows:

- Rows `0..node_count` are node KCL equations in amperes.
- Rows `node_count..dimension` are ideal voltage-source constraints in volts in DC and transient-step systems. Row indices are assigned from `voltage_source_rows` while stamping.
- Initial-state MNA has extra voltage rows for independent capacitor initial-voltage constraints as well as voltage sources; its `voltage_constraints` list defines them.
- A nonlinear DC solve reevaluates the original Shockley branch law into those same KCL rows and the same voltage-constraint rows. It must not assess only the Newton tangent system.

The repeated-RC bake-off reports an rsparse discharge case where a zero-RHS voltage-source row has `eta = 1` while its absolute residual is about `1.74e-15 V`. The standard eta result is correct: its equation has an extremely small denominator. It should remain visible even if an additional engineering-unit residual criterion accepts the row.

## Minimal typed policy

Use row-kind metadata captured at assembly, not a guess made by a backend after solving:

```rust
enum MnaRowKind {
    Kcl,
    VoltageConstraint,
}

struct MnaResidualTolerances {
    kcl_absolute: Amps,
    voltage_constraint_absolute: Volts,
    relative: f64, // dimensionless
}
```

One shared dimensionless relative tolerance is the smallest justified initial policy. Add separate KCL and voltage relative fields only if data show that the two equation families need different policies. Keep the absolute term unit typed by row kind. Avoid a generic tolerance framework until another equation family requires it.

For each original, unpermuted row `i`, compute:

```text
r_i      = b_i - sum_j A_ij x_j
scale_i  = |b_i| + sum_j |A_ij x_j|
bound_i  = absolute_tolerance(kind_i) + relative_tolerance * scale_i
accept_i = |r_i| <= bound_i
```

`scale_i` has the same unit as the equation: A for a KCL row and V for a voltage constraint. Do not insert `max(1, scale_i)`: the bare `1` has no physical unit and would make the policy scale/unit dependent. The absolute/relative acceptance and standard eta must be returned as separate findings; a pass of one must never overwrite or conceal a failure of the other. Useful compact output is the two booleans plus the worst row's kind/index, signed residual, scale, configured bound, and eta.

Factor row evaluation once so the existing eta and the new absolute/relative assessment use the same original-matrix products and residuals. Validate that row metadata length equals matrix order, indices are in bounds, all input and intermediate values are finite, and tolerances are finite and nonnegative. A practical upper bound such as `relative <= 1` may be enforced, but any bound must be documented. Reject overflow in `relative * scale` or in the allowed-bound sum; never treat an infinite bound as a pass. An exact zero row with zero RHS has residual and eta zero. A zero-RHS but nonzero-scale row can still have eta near one and a roundoff-sized residual; only its explicitly configured absolute term should rescue that case.

## Boundary and defaults

- Do not add production `Default` values for the physical absolute tolerances. There is no cross-model evidence to justify an engineering default.
- Keep the existing `MAX_COMPONENTWISE_BACKWARD_ERROR = 1e-12` and all current solve acceptance behavior unchanged while evaluating the new criterion.
- Start with an explicit fixture/bake-off configuration (or an opt-in diagnostic call). Label any A/V thresholds as local fixture gates and explain their reference scale and roundoff margin. Do not promote the observed `1.74e-15 V` into a global tolerance.
- If a later policy is allowed to accept/reject production solves, make the selected criterion explicit in options and result metadata and report both outcomes. Do not silently switch from eta to mixed absolute-relative acceptance.

## Assembly, units, and signs

Store row kinds next to the assembled `entries` and `rhs`, or build a validated row-kind vector in the same stamping function. For DC and transient steps the node count and `voltage_source_rows` provide an exact split; for initial-state validation, derive the tail rows from the independent `voltage_constraints` list (including capacitor constraints). The nonlinear residual must retain this mapping while it evaluates the original device equations.

Compute residuals against the pre-factorization system and its original row order. Sparse LU pivoting/reordering is an internal solver detail and must not move the caller's row-unit metadata. The check must not alter stamping or signs: ideal-source branch current remains positive positive-terminal-to-negative-terminal; a source constraint remains `V(+) - V(-) = e`; a current source directed p→n contributes `-I` at p and `+I` at n. The absolute acceptance uses magnitude, but the reported signed residual should state one fixed convention (`b - A x` is already used by the linear helper). Use `Amps` for a KCL residual and `Volts` for a constraint residual at the conversion boundary; keep f64 SI arithmetic internally.

For the external benchmark fixtures, row-kind metadata belongs to the original fixture matrix, not to faer/rsparse/KLU adapters. All backends must receive the same original rows, units, and thresholds so the comparison cannot be changed by backend ordering.

## Focused tests and references

1. **Row-classification test:** a small source/resistor DC system asserts each node row is KCL/A and each ideal-source row is voltage/V. Add an initial-state case with one independent capacitor voltage constraint to cover the non-source voltage row.
2. **Observed zero-source-row case:** evaluate the RC discharge result with its `~1.74e-15 V` source-row residual and report both facts: unchanged `eta = 1` (still fails the existing `1e-12` gate) and passes an explicitly fixture-configured absolute/relative check. This is diagnostic evidence only until a policy decision is made.
3. **Zero-scale/zero-residual case:** all-zero row, zero RHS, and finite solution yields eta 0 and passes. A malformed nonzero residual with zero scale cannot silently pass.
4. **KCL exact-zero case:** construct a zero-RHS KCL row with a roundoff-scale residual, verify its absolute tolerance is interpreted in amperes and that changing the A tolerance changes only the mixed-policy result, not eta.
5. **Scale cases:** use equivalent circuit equations at 1 V and 1 kV, and at 1 mA and 1 A. Verify the relative term scales with the original row scale, while the typed absolute term remains in the proper unit. Include a large voltage constraint beside a small-current KCL row to ensure reporting/acceptance is rowwise rather than normwise.
6. **Input and arithmetic rejection:** wrong row-kind count, negative/non-finite absolute or relative tolerances, non-finite matrix/RHS/solution, and overflowed residual/allowed-bound arithmetic return explicit failure instead of a pass.
7. **Preservation regression:** existing componentwise eta tests and the rsparse `eta=1` fixture assertions remain unchanged; new reporting must not change solver status or the `componentwise_backward_error` values.

Expected results should be calculated from the exact hand-stamped row and stated scales. If a tolerance is based only on the observed floating-point residual, label it a fixture regression threshold, not a validated general error bound. The current evidence demonstrates one RSparse/AMD row-order behavior, not that all solver backends or physical systems need this acceptance policy.
