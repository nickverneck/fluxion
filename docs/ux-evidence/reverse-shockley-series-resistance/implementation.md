# Reverse Shockley with series resistance: implementation report

## Scope and reference

This follow-up extends the reverse-asymptote arithmetic handling to a
fixed-temperature ideal Shockley diode with nonzero lumped series resistance.
The test is in [`crates/circuit/src/lib.rs`](../../../crates/circuit/src/lib.rs)
as `solves_series_resistance_reverse_root_near_saturation_asymptote`.

It uses `Is=1e-12 A`, `n=1`, `T=300 K`, `Rs=1e9 Ω`, and a node-to-ground
current sink stored as `Isink=Is*(1−1e−12)`. The regression derives the
representable difference from those actual `f64` inputs:

```text
ΔI = Is − Isink = 1.00004843587953932e−24 A
Vj = VT * ln(ΔI / Is)
ID = −Isink
Vterminal = Vj + Rs*ID = Vj − Rs*Isink
VT = 8.617333262145179e−5 V/K * 300 K
```

The test checks both component insertion orders and default/explicit
`max_iterations=50` calls. It checks the independent terminal voltage within
`2e−12 V`, diode current, reported sink current, and signed KCL within
`1e−3*ΔI`, negative diode/terminal polarity, matrix order, and the original
componentwise backward error `<=1e−12`. The current bound is gap-scaled; it is
not based only on the much larger `Is` scale. The explicit-50 call exercises
the options API and equals the current default iteration cap.

## Edge-case follow-up

The follow-up coverage adds three boundary checks without changing solver
code or tolerances:

- A grounded `Rs=1e9 Ω` diode with no sources has the exact zero-bias
  equilibrium `Vterminal=ID=0`. Default and explicit-50 solves preserve that
  exact state and pass the original componentwise residual gate.
- For `Isink=Is*1e−17`, the independent terminal root is
  `VT*ln1p(−Isink/Is)−Rs*Isink`, with `Is=1e−12 A`, `T=300 K`, and
  `Rs=1e9 Ω`. The reference uses `ln1p` because forming `1−Isink/Is` rounds
  to one. Both insertion orders and default/explicit-50 solves check the
  negative terminal voltage, negative diode current, positive sink current,
  terminal voltage within `1e−33 V`, current/KCL error within `1e−3*Isink`,
  and componentwise backward error `<=1e−12`.
- At exact `Isink=Is` with the same nonzero `Rs`, KCL again requires
  `exp(Vj/VT)=0`, which has no finite solution. Both insertion orders and
  default/explicit-50 solves return a DC Newton nonconvergence diagnostic;
  the mathematical equation, rather than the generic diagnostic, establishes
  nonexistence.

These checks cover zero and near-zero reverse bias plus the exact ideal-law
endpoint. They do not change or broaden the physical model.

## Baseline failure

Before any solver change, the new regression failed on the first element order
and default options. The old residual rounded the diode and sink branches to
exactly zero KCL while their voltage was on a rounded-current plateau:

```text
Rs=1.000e9 Ω, gap=1.000e-24 A, reversed=false:
V=-7.1531542112154256e-1 V
expected -7.1531589985395594e-1 V
ID=-9.9999999999899993e-13 A
KCL=0.000e0 A
```

The terminal-voltage error was `+4.78764e−7 V`. Thus the solver's backward
error check alone did not expose this finite-root error; the independent
inverse-law voltage assertion did. The rounded `gap` in the captured output is
for display only; the test and reference retain the actual `f64` difference
shown above.

Immediately after the arithmetic change, the four option/order combinations
reported `Vterminal=−7.1531589985395594e−1 V`,
`ID=−9.9999999999899993e−13 A`, and zero signed KCL in the captured run.

## Arithmetic change

The nonlinear tangent and original-equation residual now reuse one
`ShockleyTerminalEvaluation`, including its junction voltage and terminal
conductance. For reverse junction exponent `xj < −1`, the current decomposition
is `I = −Is + Is*exp(xj)`. With series resistance the tangent intercept is
decomposed as

```text
I − Gterminal*Vterminal
  = −Is + [Is*exp(xj) − Gterminal*Vterminal]
```

In this reverse region `Vterminal<0`, so the exponential term and the negated
conductance/voltage product add in the bracket. The existing compensated MNA
row sums retain each small correction until the complete row is assembled.
This leaves the junction law, series inversion law, threshold `xj<−1`,
convergence thresholds, and tolerances unchanged. At `xj=0`, stored `Is`
values remain exact; for `−1<=xj<0`, direct `expm1` evaluation remains active.
The established `Rs=0` tangent correction expression is unchanged, as are
forward-bias paths.

## Validation

All commands ran in `/home/nick/dev/fluxion`:

- Before the solver patch, the focused regression failed with the voltage
  mismatch above.
- After the patch,
  `cargo test -p electrocad-circuit solves_series_resistance_reverse_root_near_saturation_asymptote`
  — 1 passed.
- The edge-case follow-up,
  `cargo test -p electrocad-circuit shockley_series_resistance -- --nocapture`
  — 4 passed (including the new zero/tiny-current and exact-endpoint tests).
- `cargo test -p electrocad-circuit --all-targets` — 97 circuit library
  tests and 37 example tests passed; 134 passed total, none failed.
- `cargo clippy -p electrocad-circuit --all-targets -- -D warnings` — passed.
- `cargo check --workspace --all-targets` — passed.
- `cargo test --workspace --all-targets` — passed across the workspace.
- `cargo fmt --all` and `cargo fmt --all -- --check` — passed.
- `git diff --check` — passed.

Fresh independent source review approved the arithmetic and edge-case
coverage with no blockers. The reviewer independently checked the roots,
signs, stored-f64 current gap, exact endpoint argument, and unchanged `Rs=0`
path; its focused series-resistance test filter passed (4 tests).

## Limits

This is one synthetic fixed-temperature no-breakdown DC operating point. It
does not validate physical leakage or reverse breakdown, broad series
resistance ranges, temperature coupling, diode charge, or general nonlinear
convergence. The test relies on the ideal Shockley law and does not imply that
the reported reverse current describes a real device near breakdown.

