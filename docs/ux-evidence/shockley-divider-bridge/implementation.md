# Two-divider Shockley bridge DC reference

## Scope

Added one test-only DC reference in
[`crates/circuit/src/lib.rs`](../../../crates/circuit/src/lib.rs#L4844). Two
grounded 1 kΩ / 1 kΩ dividers, driven by ideal sources, connect midpoint A to
midpoint B through a single ideal fixed-temperature Shockley diode oriented
A→B. The source pairs are `(1.4 V, 0.2 V)` and `(0.2 V, 1.4 V)`, giving
differential Thevenin source values `Δ=+0.6 V` and `Δ=−0.6 V`.

The independent reference reduces each divider to `Vs/2` and `500 Ω`, then
bisects

```text
Is * expm1(v / VT) − (Δ − v) / 1 kΩ = 0
VT = 8.617333262145179e−5 V/K * 300 K
```

on `[0 V, 0.6 V]` for forward polarity or `[-0.6 V, 0 V]` for reverse
polarity. It derives the diode current from the ideal Shockley equation and
recovers each midpoint from its Thevenin source and resistance. The expected
forward values are `v≈0.4807604616303607 V`, `ID≈+1.19239538369639e−4 A`,
`VA≈0.6403802308151805 V`, and `VB≈0.1596197691848195 V`. Reverse values are
`v≈−0.599999999 V`, `ID≈−9.99999999917e−13 A`, `VA≈0.1000000005 V`, and
`VB≈0.6999999995 V`.

For each polarity the test checks default options, explicit
`max_iterations=50`, and reversed component insertion order. It compares all
node voltages and resistor, ideal-source, and diode branch currents; verifies
their expected signs; restates KCL at both divider midpoints and both source
nodes; and requires original-equation componentwise backward error `<=1e−12`.
The two solver-option results are exactly equal for each insertion order.

## Tolerances and limits

The scalar bisection runs 200 iterations on a finite monotone bracket. Its
golden node/root checks use `2e−15 V`; the forward current uses `2e−18 A` and
the reverse current uses `1e−24 A`. These bounds cover binary64 rounding in
the bisection and golden-value evaluation. Circuit node/root comparisons use
`2e−12 V`, twice the default absolute voltage-update tolerance. The diode
current bound is `2e−15 A`; other branch values use `2e−12 A`. Independently
restated KCL uses `2e−15 A`, and the solver's original-equation acceptance
gate is checked at `1e−12` componentwise backward error. These are fixture
comparison limits, not physical uncertainty or general solver error bounds.

This slice validates only this grounded divider topology and the stated
fixed-temperature ideal Shockley law. It does not model reverse breakdown,
charge storage, series resistance, temperature-dependent saturation current,
self-heating, general bridge behavior, general nonlinear convergence, or
SPICE/field/electrochemical/distributed-thermal behavior. It changes no solver
policy, production API, UI, or dependency.

Fresh independent source/numerical review approved the topology, scalar
reference, sign conventions, KCL equations, and tolerance choices with no
blockers. It noted that the explicit 50-update option equals the current
default iteration cap, and that raw command output was not archived; see the
[source review](source-review.md).

## Validation

All commands below completed successfully in `/home/nick/dev/fluxion`:

- `cargo fmt --all` — completed successfully.
- `cargo test -p electrocad-circuit solves_two_divider_shockley_bridge_across_source_polarities -- --nocapture` — 1 passed, 0 failed; 85 filtered out.
- `cargo test -p electrocad-circuit --all-targets` — 86 circuit library tests passed; 37 example tests passed across the sparse RC ladder (8), sparse RC transient (6), sparse two-pole RC (5), sparse series RLC (5), and sparse solver bake-off (13). The profile example contains no tests. Overall, 123 tests passed and none failed.
- `cargo clippy -p electrocad-circuit --all-targets -- -D warnings` — passed with no warnings.
- `cargo check --workspace --all-targets` — passed for all workspace packages and targets.
- `cargo fmt --all -- --check` — passed.
- `git diff --check` — passed.

No validation failures occurred. Workspace tests and workspace-wide Clippy
were not run; the complete circuit package test targets and strict circuit
package Clippy were run, and the workspace all-target check passed.
