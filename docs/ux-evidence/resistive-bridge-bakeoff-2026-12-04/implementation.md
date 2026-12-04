# Multi-loop resistive bridge bake-off fixture

## Change

Added a benchmark-only, hand-stamped 4-unknown/11-entry DC MNA system to
`sparse_solver_bakeoff`. The 12 V independent source feeds two resistor legs:
1 kΩ over 2 kΩ on node A, and 1.5 kΩ over 1 kΩ on node B. A 1 kΩ resistor
bridges A to B. The source branch current is positive from the source's
positive terminal to ground. The fixture is checked before the generated-grid
benchmark and is not included in solver timing rows.

The nodal equations reduce to `15 v_a - 6 v_b = 72` and
`-6 v_a + 16 v_b = 48`, giving `v_a = 120/17 V` and `v_b = 96/17 V`.
Ohm's law yields 21/4250 A through source-to-A, 3/850 A from A to ground,
18/4250 A through source-to-B, 24/4250 A from B to ground, and 6/4250 A from
A to B. The source current is `-39/4250 A` under the declared sign convention.

Faer and rsparse run by default. `check_bridge` also includes KLU when the
existing `klu-benchmark` feature is enabled, and the feature-gated KLU example
test calls it. The benchmark retains original-equation componentwise
backward-error validation and checks each node voltage, source current, and
resistor branch current against its independent rational reference.

## Acceptance and limits

This fixture requires `eta <= 1e-12`, voltage error `<= 1e-12 V`, and branch
current error `<= 1e-15 A`. These are regression limits for the stated
moderate-scale, hand-derived linear circuit and f64 roundoff; they are not
general error bounds. It adds a multi-loop passive network to the backend
quality checks, but does not add a production component, transient behavior,
performance timing, a VCVS device model, or cross-platform packaging evidence.

The KLU feature path is wired but could not be built or run on this host:
SuiteSparse/KLU development libraries are not installed. Its test remains
feature-gated; no KLU result is claimed for the bridge fixture.

## Validation

- `cargo test -p electrocad-circuit --example sparse_solver_bakeoff`: 12 passed.
- `cargo test -p electrocad-circuit`: 40 passed.
- `cargo run -p electrocad-circuit --example sparse_solver_bakeoff -- --widths 2 --contrasts 1 --repetitions 1`: passed; both default backends accepted the bridge fixture and emitted the expected grid rows.
- `cargo build -p electrocad-circuit --all-targets`: passed.
- `cargo clippy -p electrocad-circuit --all-targets -- -D warnings`: passed.
- `cargo fmt --all --check` and `git diff --check`: passed.

See the [solver evaluation](../../mna-solver-evaluation.md) for the derivation
and acceptance assumptions.
