# Floating source constraint with a series Shockley diode

## Scope

This adds one test-only DC reference for the fixed-temperature ideal Shockley
model with nonzero lumped series resistance. The circuit has an ungrounded
`0.7 V` ideal source between two nodes, a `1 kΩ` resistor from each source node
to ground, and a `ground → negative-node` diode with `Is=1e-12 A`, `n=1`,
`T=300 K`, and `Rs=18 Ω`. It does not change solver code, tolerances, or
convergence policy.

## Independent reference

The reference bisects diode junction voltage `Vj` over `[0 V, 1 V]` and uses
the fixed-temperature constitutive law

```text
Id = Is * expm1(Vj / (n * VT))
Vterminal = Vj + Rs * Id
R(Vj) = (Vs - Vterminal)/Rp - Vterminal/Rn - Id
VT = 8.617333262145179e-5 V/K * 300 K
```

Here `Vterminal = -Vnegative`; the positive source node is
`Vpositive = Vs + Vnegative`. The scalar supernode residual has opposite signs
at the bracket endpoints and decreases monotonically over the bracket. It is
evaluated independently of circuit MNA assembly and Newton iteration.

The reference values are:

| Quantity | Reference |
|---|---:|
| Junction voltage | `0.3496131245487294 V` |
| Diode current, ground to negative node | `0.0007468638055416836 mA` |
| Terminal voltage | `0.3496265680972291 V` |
| Positive source node | `0.3503734319027708 V` |
| Negative source node | `−0.3496265680972291 V` |
| Positive return resistor current | `0.3503734319027708 mA` |
| Negative return resistor current | `−0.3496265680972291 mA` |
| Ideal source branch current, positive to negative | `−0.3503734319027708 mA` |

## Checks and limits

The regression checks both node voltages, all device/resistor/source branch
values and signs, source voltage, positive-node KCL, negative-node KCL,
supernode KCL, and the original MNA componentwise backward error. It exercises
default and explicit 50-update solves for both element insertion orders.
Solver voltage error is
bounded by `2e-12 V`, branch-current error by `3e-15 A`, and solved
componentwise backward error by `1e-12`. The current tolerance is a numerical
fixture bound, not physical uncertainty.

This is one synthetic ungrounded source-constraint topology. It does not
establish general nonlinear convergence or validate reverse breakdown, charge,
temperature-dependent properties, self-heating, or a calibrated diode.

## Validation

- `cargo test -p electrocad-circuit solves_floating_source_constraint_with_series_shockley_diode_against_bisection -- --nocapture` — 1 passed.
- `cargo test -p electrocad-circuit --all-targets` — 98 library tests and 37 example tests passed.
- `cargo check -p electrocad-circuit --all-targets` — passed.
- `cargo clippy -p electrocad-circuit --all-targets -- -D warnings` — passed.
- `cargo fmt --all -- --check` — passed.
- `git diff --check` — passed.
