# Current-source-driven Shockley tangent-conductance sweep

## Scope

The existing test-only DC reference now sweeps a single node connected to a
ground-to-node `1 mA` ideal current source and a node-to-ground fixed-temperature
Shockley diode (`n=1`, `T=300 K`) over `Is=[1e-3,1e-6,1e-12,1e-18] A`. The
independent inverse Shockley law `V=VT*ln1p(I/Is)` pins the roots:

| `Is` (A) | Reference node voltage (V) | Root/initial tangent-conductance ratio `1+I/Is` |
|---:|---:|---:|
| `1e-3` | `0.0179192407638041` | `2` |
| `1e-6` | `0.17860512707939255` | `1001` |
| `1e-12` | `0.5357378640168374` | `1e9+1` |
| `1e-18` | `0.8928964399849757` | `1e15+1` |

The ratio follows from the analytical diode differential conductance
`g=(Is/VT)*exp(V/VT)` and the inverse-law identity `exp(V/VT)=1+I/Is`. It
spans about fifteen orders of magnitude from the zero-volt initial tangent to
the root. This synthetic parameter range is an algorithm/reference sweep, not
a calibrated material or device envelope, a matrix condition number, or a
general convergence guarantee.

For every `Is`, the reference checks the golden root, positive `1 mA`
source/diode branch currents under the ground-to-node and node-to-ground
conventions, one-node KCL, and original-equation componentwise backward error
for default and explicit `max_iterations=50` solves, in both source/diode
insertion orders. Golden roots use `2e-15 V`, suitable for the closed-form
binary64 evaluation; solved nodes use `2e-12 V`, twice the configured
`1e-12 V` absolute update tolerance. Branch currents and KCL use `2e-15 A`;
componentwise backward error must be `<=1e-12`.

The earlier [source review](source-review.md) covered the original
`Is=1e-18 A` case only. A fresh independent review of the four-case range sweep
approved its values, signs, initialization premise, and limits with no
blockers; see [range-review.md](range-review.md). It notes that explicit
`max_iterations=50` matches the current default cap and that this sweep does
not establish general convergence. No solver policy, dependency, or production
behavior changed.

## Validation

Commands and results from `/home/nick/dev/fluxion`:

| Command | Result |
|---|---|
| `cargo test -p electrocad-circuit solves_stiff_shockley_diode_with_current_source_against_inverse_law` | Passed: 1 test, 0 failed. |
| `cargo test -p electrocad-circuit --all-targets` | Passed: 87 library tests and 37 example tests (124 total), 0 failed. |
| `cargo clippy -p electrocad-circuit --all-targets -- -D warnings` | Passed with no warnings. |
| `cargo check --workspace --all-targets` | Passed. |
| `cargo fmt --all` | Passed. |
| `cargo fmt --all -- --check` | Passed. |
| `git diff --check` | Passed. |

All four saturation-current cases passed the focused solve with both option
paths and insertion orders. No case failed, so no solver-policy change was
needed.
