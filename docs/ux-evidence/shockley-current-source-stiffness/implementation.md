# Current-source-driven Shockley stiffness reference

## Scope

Added one test-only DC reference for a single node connected to a ground-to-node
`1 mA` ideal current source and a node-to-ground fixed-temperature Shockley
diode (`Is=1e-18 A`, `n=1`, `T=300 K`). The inverse Shockley relation gives
`V=VT*ln1p(I/Is)=0.8928964399849757 V`, independently of MNA/Newton. The
reference checks the golden root, both positive `1 mA` branch-current
conventions, one-node KCL, and the original-equation componentwise backward
error for default and explicit `max_iterations=50` solves, in both source/diode
insertion orders.

At the zero-volt initial state, the diode differential conductance is
`Is/VT≈3.86817270718336e-17 S`; at the closed-form root it is
`(Is/VT)*exp(V/VT)≈0.038681727071833566 S`, a change of about `1e15`. This
records a large local tangent-conductance change for this fixture; it is not a
matrix condition number or a general convergence guarantee, and it changes no
solver policy. The synthetic ideal finite-temperature model excludes
reverse breakdown, charge storage, series resistance, temperature dependence,
and self-heating. It is not a calibrated diode model or a claim of general
nonlinear convergence.

The golden root uses `2e-15 V`, appropriate for the closed-form f64 evaluation.
The solved node uses `2e-12 V`, twice the configured `1e-12 V` absolute update
tolerance. Branch currents and KCL use `2e-15 A`; componentwise backward error
must be `<=1e-12`. No dependency, UI, or production solver change was made.

## Validation

Commands and results from `/home/nick/dev/fluxion`:

| Command | Result |
|---|---|
| `cargo test -p electrocad-circuit solves_stiff_shockley_diode_with_current_source_against_inverse_law` | Passed: 1 test, 0 failed. |
| `cargo test -p electrocad-circuit --all-targets` | Passed: 87 circuit library tests and 37 example tests; zero failures. Example targets without tests also completed successfully. |
| `cargo clippy -p electrocad-circuit --all-targets -- -D warnings` | Passed with no warnings. |
| `cargo check --workspace --all-targets` | Passed. |
| `cargo fmt --all` | Passed; formatting applied. |
| `cargo fmt --all -- --check` | Passed. |
| `git diff --check` | Passed. |

The focused test passed under both option paths and both insertion orders. The
current solver did not fail this reference, so no solver-policy change was
needed.

Fresh independent numerical review approved the inverse-law reference, signs,
KCL, initialization premise, and tolerances with no blockers. It notes that
explicit `max_iterations=50` matches the current default cap, and that the
tangent ratio is local to this diode fixture rather than a matrix condition
number or general convergence claim; see the [source review](source-review.md).
