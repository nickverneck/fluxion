# Nonlinear worst-row failure diagnostics

## Scope

Nonlinear DC iteration-limit and line-search errors now carry the worst row of
the original nonlinear MNA equations. The report includes its zero-based
unpermuted row index, KCL node or voltage-source identity, signed `b-Ax`
residual, componentwise scale, and row eta. For nonlinear equations, the scale
is the sum of magnitudes of the original equation terms and the RHS magnitude;
it is not a tangent-matrix `|A*x|` scale. KCL quantities are typed in amperes;
ideal voltage constraints are typed in volts. Ties retain the first row in
deterministic original MNA order.

An iteration-limit diagnostic identifies the final current iterate. A
line-search diagnostic identifies the last finite rejected trial and records
its step scale. The recoverable diode range errors are backtracked with
decreasing step fractions toward the current, already evaluable iterate. If no
finite candidate is found, the solver returns the diode-specific range error
instead of a line-search failure. A line-search failure therefore cannot end
on an unevaluable diode trial under the current model; no artificial fallback
test was added.

No convergence criterion, merit function, iteration limit, or acceptance
threshold changed. Eta remains a dimensionless componentwise backward error;
it is not a forward voltage/current error. These diagnostics do not estimate
rank, prove singularity, or establish whether a finite nonlinear root exists.

## Independent references

The iteration-limit and line-search KCL checks use the fixed-300 K, ideal
Shockley `Is=1e-12 A`, `n=1` diode on a `0.7 V` source and `1 kΩ` resistor.
At the zero initial diode voltage, the independent first Newton target follows
from `g(0)=Is/VT` and

```text
(Vd - Vs)/R + g(0)*Vd = 0
Vd_target = (Vs/R) / (1/R + g(0))
```

The test reconstructs the capped or backtracked candidate, diode current,
source branch current, and both original KCL rows without using MNA assembly or
the production Newton routine. It checks residual, scale, eta, row identity,
evaluation state, and the final line-search scale. Both source-first and
reversed element insertion orders are covered.

A second check uses the existing ungrounded `0.7 V` source, dual `1 kΩ`
returns, and ground-to-negative-node Shockley topology. Its initial state
leaves a finite voltage-constraint residual. The test independently solves the
zero-bias tangent using supernode KCL and reconstructs the failed trial's
constraint residual `Vs - (Vplus - Vminus)` and scale in volts. It checks the
source identity and both element insertion orders.

## Validation

- `cargo fmt --all --check` — passed.
- `cargo test -p electrocad-circuit --all-targets` — passed; 145 tests across
  the circuit library and sparse-bakeoff examples, with no failures.
- `cargo clippy -p electrocad-circuit --all-targets -- -D warnings` — passed.
- `cargo check --workspace --all-targets` — passed.
- `git diff --check` — passed.

## Limits

This covers failure localization for the existing fixed-temperature Shockley
model. General rank-revealing diagnostics, nonlinear root-existence analysis,
other nonlinear device models, and broader convergence envelopes remain open.
