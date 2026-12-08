# Current-source Shockley reference: independent numerical review

Date: 2026-12-08

## Result

**Approved with no blockers.** The reviewer independently checked the inverse
Shockley reference, tangent conductances, source and diode branch orientations,
one-node KCL, zero initial-state premise, tolerances, and model scope.

At 300 K, `VT=0.025851999786435537 V` and
`VT*ln1p(1e15)=0.8928964399849757 V`. The initial diode differential
conductance is `Is/VT≈3.86817270718336e−17 S`; at the root it is
`(Is/VT)*exp(V/VT)≈0.038681727071833566 S`, a ratio of approximately `1e15`.
The source is directed ground-to-node and the diode node-to-ground, so both
reported branch currents are positive and the one-node KCL is
`ID−Isource=0`.

The nonlinear solver state starts at zero and only seeds voltage-source-
constrained nodes, so a current-source-only circuit genuinely starts this
fixture at zero volts: [`lib.rs`](../../../crates/circuit/src/lib.rs#L1098).
The test covers both insertion orders, default and explicit
`max_iterations=50`, node and branch values, sign checks, one-node KCL, matrix
order, and componentwise backward error: [`lib.rs`](../../../crates/circuit/src/lib.rs#L4678).
The documented `2e−15 V` golden-root, `2e−12 V` solver-node, and `2e−15 A`
branch/KCL bounds are consistent with the closed-form reference, solver update
tolerance, and binary64 arithmetic.

The model claim is limited to a fixed-temperature ideal Shockley diode and
this synthetic current-source circuit. The tangent-conductance ratio describes
this local nonlinear scale change; it is not a matrix condition number or a
general convergence guarantee. Reverse breakdown, charge, series resistance,
temperature dependence, self-heating, and broader convergence behavior remain
outside scope.

## Non-blocking notes

- Explicit `max_iterations=50` equals the current default cap. The test
  exercises the explicit-options API path but not a distinct iteration limit.
- The implementation report lists validation commands and results; this
  reviewer checked the report/source but did not rerun tests or inspect raw
  command output.
