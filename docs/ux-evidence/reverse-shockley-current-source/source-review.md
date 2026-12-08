# Reverse-asymptote Shockley current-source reference: independent review

Date: 2026-12-08

## Result

**Approved with no blocking issues.** The reviewer independently verified the
inverse-law roots, tangent-conductance ratios, branch signs, KCL, finite-root
domain, pA-scale checks, initialization assumptions, and model limits.

At 300 K, `VT=0.025851999786435537 V`. For a node-to-ground current sink
`Isink=f*Is` in parallel with a node-to-ground ideal diode,
`ID+Isink=0` and `ID=Is*expm1(V/VT)`, so
`V=VT*ln1p(-f)` and `g(V)/g(0)=exp(V/VT)=1-f`. The finite-root domain is
`0<f<1`; at `f=1` there is no finite root. The roots for `f=0.9,0.99,0.999`
are `−0.0595264293323317`, `−0.119052858664663`, and
`−0.178579287996995 V`, within the test's `2e−15 V` bound. Diode branch
currents are `−9e−13`, `−9.9e−13`, and `−9.99e−13 A`; source branch currents
are the matching positives. The `3e−24 A` bound is `3e−12` relative to `Is`.

The test correctly checks both branch signs, signed one-node KCL, matrix order,
and componentwise backward error for all fractions, both insertion orders, and
default plus explicit `max_iterations=50` solves. The unconstrained node starts
at zero, and the default cap is 50. Reverse breakdown and other real-diode
effects are explicitly outside the synthetic ideal-model scope.

## Non-blocking note

The explicit `max_iterations=50` path uses the current default cap, so this
checks the explicit-options API path but not a different iteration limit.
