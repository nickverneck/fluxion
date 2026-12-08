# Anti-parallel Shockley diodes with series resistance

## Scope and assumptions

This adds one test-only DC reference for two anti-parallel fixed-temperature
ideal Shockley diodes with nonzero lumped series resistance. A `1 kΩ` resistor
connects an ideal `±5 V` supply to the diode node. D1 is node-to-ground with
`Is=1e-12 A`, `n=1`, and `Rs=18 Ω`; D2 is ground-to-node with `Is=2e-11 A`,
`n=1.5`, and `Rs=27 Ω`. Both junctions are held at `300 K`. The synthetic
reverse currents are the ideal model's no-breakdown behavior, not predictions
for real parts.

No production solver code, tolerance, or convergence policy changed.

## Independent reference

For each trial terminal voltage, a scalar bisection solves

```text
Vterminal = Vjunction + Rs * Is * expm1(Vjunction / (n * VT))
```

over `[-2 V, 1 V]`, then evaluates the corresponding diode current. A second
scalar bisection solves the shared-node equation

```text
ID1(Vnode) - ID2(-Vnode) = (Vs - Vnode) / R
```

over `[0 V, 1 V]` for `+5 V`, and `[-1 V, 0 V]` for `−5 V`. Both use
monotone constitutive equations and finite brackets with sign-checked
endpoints; neither uses the circuit's MNA assembly or Newton iteration.

| Supply | Node voltage | D1 current | D2 current | Load current |
|---|---:|---:|---:|---:|
| `+5 V` | `0.6519970315237225 V` | `4.348002948476262e-3 A` | `−1.999999900233524e-11 A` | `4.348002968476278e-3 A` |
| `−5 V` | `−0.8545096629845919 V` | `−9.999999999999955e-13 A` | `4.145490336015425e-3 A` | `−4.145490337015409e-3 A` |

The test pins these reference values, checks both diode orientations and source
polarities, both element insertion orders, default and explicit 50-update
solves, the exact `±5 V` source-node constraint, branch signs/values, junction
and supply KCL, and original-equation componentwise backward error. Solver
tolerances are `2e-12 V` for the diode node,
`3e-12 A` for the conducting diode, `2e-19 A` for the reverse leakage,
`3e-15 A` for load/source current, and `1e-12` for solved componentwise
backward error. The reference's golden-value tolerances pin the bisection
implementation and are separate from solver acceptance tolerances.

## Validation

- `cargo test -p electrocad-circuit solves_antiparallel_series_resistance_diodes_in_both_source_polarities -- --nocapture` — 1 passed.
- `cargo test -p electrocad-circuit --all-targets` — 99 library tests and 37 example tests passed.
- `cargo check -p electrocad-circuit --all-targets` — passed.
- `cargo clippy -p electrocad-circuit --all-targets -- -D warnings` — passed.
- `cargo fmt --all -- --check` — passed.
- `git diff --check` — passed.

This single synthetic reference does not validate reverse breakdown, junction
charge, temperature-dependent properties, self-heating, or broad nonlinear
convergence.
