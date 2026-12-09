# Current-source-driven parallel series-resistance diode reference

## Scope

- Source SHA-256: `88ca69a1d090d3a08e5e806dd56f1e9a2198f259ff9db3279453e13b76dedc1d`
- Status: implementation, local validation, and fresh independent numerical/source review passed.

Added a test-only nonlinear DC reference for a current source feeding a
resistor and two unequal Shockley diodes in parallel. Both diode branches use
nonzero lumped series resistance. This extends existing coverage: the prior
current-source split reference used a resistor in parallel with a *series
string* of two ideal diodes, while the ideal parallel-diode reference used a
voltage source and zero series resistance.

The new fixture uses `I_source=1 mA`, `R_load=1 kΩ`, and fixed `T=300 K`:

| Branch | `Is` | `n` | `Rs` |
|---|---:|---:|---:|
| D1 | `1e−12 A` | 1 | `18 Ω` |
| D2 | `2e−11 A` | 1.5 | `47 Ω` |

The independent reference uses nested scalar bisection. It inverts each
terminal law `Vt(I)=n*VT*ln1p(I/Is)+Rs*I` on `[0,V/Rs]`, then solves the shared
node KCL `V/R_load + I_D1(V) + I_D2(V) = I_source` on `[0 V, I_source*R_load]`
or `[0 V,1 V]`. It does not call production diode inversion, MNA assembly, or
Newton helpers. Full derivation and bracket-sign justification are in the
[numerical methods note](../../numerical-methods.md#current-source-driven-parallel-shockley-branches-with-series-resistance).

The golden solution is `V≈0.5240479608004418 V`,
`I_D1≈0.461415647244400 mA`, `I_D2≈0.01453639195515814 mA`, and
`I_R≈0.5240479608004418 mA`. Scalar golden tolerances are `2e-15 V` and
`2e-18 A`; these allow a few binary64 rounding steps around the nested
bisection result. Solver comparisons use `2e-12 V` and `2e-15 A`, consistent
with the neighboring nonlinear DC references, alongside the original-row
componentwise backward-error gate `<=1e-12`. The test also checks positive
source and branch directions, KCL, default and explicit 50-update paths, and
forward/reversed element insertion.

This is synthetic fixed-temperature Shockley behavior only. It excludes
reverse breakdown/avalanche, junction charge, temperature-dependent diode
properties, self-heating, electrothermal feedback, and calibrated-part
accuracy. It makes no general safeguarded-Newton convergence claim and changes
no production solver policy.

Fresh independent numerical/source review passed on the source SHA above; see
the [review report](source-review.md). No blocking issue or overclaim was
identified.

## Validation

- `cargo +1.97.1 test -p electrocad-circuit solves_current_source_split_between_resistor_and_parallel_series_resistance_diodes --lib` — 1 passed.
- `cargo +1.97.1 test -p electrocad-circuit --all-targets` — 101 circuit-library tests and 37 example tests passed.
- `cargo +1.97.1 clippy -p electrocad-circuit --all-targets -- -D warnings` — passed.
- `cargo +1.97.1 fmt --all -- --check` — passed.
- `cargo +1.97.1 build -p electrocad-circuit --all-targets` — passed.
- `git diff --check` — passed.

Scalar golden checks use `2e-15 V` and `2e-18 A`, allowing several binary64
rounding steps around the bisection roots. Solver checks use `2e-12 V` and
`2e-15 A`, consistent with neighboring DC references. Componentwise backward
error must remain `<=1e-12`; the solver's residual check is against the
original nonlinear equations.
