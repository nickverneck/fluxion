# Ungrounded source–Shockley reference: source review

## Scope

Reviewed the test-only scalar bisection helper and nonlinear circuit fixture in [`crates/circuit/src/lib.rs`](../../../crates/circuit/src/lib.rs#L2632) (helper at lines 2632–2711; test at lines 3448–3572). No production solver code was changed.

## Findings

For the ideal source constraint `Vp - Vn = Vs`, with each node connected to ground through a resistor and a diode oriented from ground (anode) to `Vn` (cathode), the supernode KCL is

```text
(Vn + Vs)/Rp + Vn/Rn - Is * expm1(-Vn/(n*VT)) = 0.
```

The diode term is subtracted because forward diode current enters the negative source node. The source branch-current sign is also consistent with the documented positive-to-negative convention: KCL at `Vp` gives `Isource = -Vp/Rp`.

An independent 80-digit decimal bisection recomputation gave `Vn = -0.3496263766218248090310148176756947... V`, `Vp = 0.3503736233781751909689851823243053... V`, and diode current `7.472467563503819379703646486105377e-7 A`. These agree with the checked-in golden values. The bisection bracket has opposite residual signs at `-Vs` and `0`; the scalar residual is monotone for the positive resistances and Shockley parameters used here.

The `2e-15 V` golden-reference bounds are wider than the independent recomputation difference and appropriate for the f64 bisection. The solver node bounds (`2e-12 V`) map to `2e-15 A` through a 1 kΩ resistor; separate branch-current bounds, KCL checks, and the `1e-12` dimensionless original-equation backward-error gate provide additional checks. These are numerical fixture tolerances, not physical uncertainty claims.

The test checks default and explicit 50-update solves, reversed element insertion, node voltages, all branch currents and signs, matrix order, and original-equation residual. The result is consistent with the source-aware seed policy: the ideal voltage-source constraint component has no source terminal tied directly to ground, so its initial node potentials are not source-seeded. The resistor paths still reference the solved network to ground.

## Validation and disposition

`cargo test -p electrocad-circuit solves_ungrounded_voltage_source_constraint_with_a_shockley_diode` — passed (1 test).

**Approved; no blocking findings.** This is a synthetic fixed-temperature ideal-Shockley DC reference. It does not validate a calibrated device, breakdown, stored charge, temperature-dependent saturation current, series resistance, self-heating, transient behavior, or general nonlinear convergence.
