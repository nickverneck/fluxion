# Current-source Shockley parameter sweep: independent review

Date: 2026-12-08

## Result

**Approved with no numerical or source blockers.** The review independently
recomputed all four inverse-Shockley roots and tangent-conductance ratios, and
checked current directions, KCL, solver initialization, tolerances, and the
synthetic model boundary.

At `T=300 K`, `VT=0.025851999786435537 V` and
`V=VT*ln1p(I/Is)` gives `0.0179192407638041`, `0.17860512707939255`,
`0.5357378640168374`, and `0.8928964399849757 V` for
`Is=[1e-3,1e-6,1e-12,1e-18] A`, with `I=1 mA`. From
`g=(Is/VT)*exp(V/VT)`, the zero-bias-to-root ratios are `1+I/Is`, namely
`2`, `1001`, `1e9+1`, and `1e15+1`. These match the pinned test values.

The source is directed ground-to-node and the diode node-to-ground. The test
correctly expects positive 1 mA branch currents and checks `ID−Isource=0` at
the node. The current-source-only nonlinear state begins at zero because the
solver seeds only voltage-source-constrained nodes. All four cases use both
insertion orders and default plus explicit `max_iterations=50`, checking node
and branch references and componentwise backward error.

The synthetic sweep is not described as a real-device operating range, matrix
condition number, or general convergence result. It covers only the fixed-
temperature ideal Shockley law at these four constructed points. The
implementation report records the validation commands and counts; this
reviewer inspected the report/source but did not rerun commands or inspect raw
output.

## Non-blocking note

The explicit `max_iterations=50` call uses the same cap as the current
default, so the comparison exercises the explicit-options API path but not a
distinct iteration budget.
