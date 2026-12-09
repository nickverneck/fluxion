# Two-source parallel series-resistance diode reference

## Scope

- Source: `crates/circuit/src/lib.rs`
- SHA-256: `1712d4e370c448051b5d0da42d048467fbb33e91df21eab2d2ff91599b9b8413`
- Status: implementation, local validation, and fresh independent numerical/source review passed.

Added a test-only fixed-temperature DC reference combining two unequal
voltage-source branches, parallel Shockley diodes, and nonzero series
resistance on both diodes. This complements existing coverage for the same
two-source topology with ideal diodes and for series-resistance devices under
other source topologies. No production solver behavior changed.

## Reference and fixture

The synthetic circuit has `V1=0.7 V` through `R1=1 kΩ` and `V2=0.35 V`
through `R2=2 kΩ`, both feeding a shared node. D1 and D2 connect that node to
ground at fixed `300 K`:

| Branch | `Is` | `n` | `Rs` |
|---|---:|---:|---:|
| D1 | `1e−12 A` | 1 | `18 Ω` |
| D2 | `2e−11 A` | 1.5 | `47 Ω` |

The independent reference uses the test-only scalar bisection for each
terminal law

```text
Vt(I) = n * VT * ln1p(I / Is) + Rs * I
VT = 8.617333262145179e−5 V/K * 300 K
```

on `[0,V/Rs]`, then bisects the shared-node KCL

```text
(0.7 V − V) / 1 kΩ + (0.35 V − V) / 2 kΩ − I_D1(V) − I_D2(V) = 0
```

on `[0 V,0.9 V]`. The first interval has a positive endpoint residual because
both sources drive current into the unbiassed node; the upper endpoint has a
negative residual because both source branches draw current from the node
while both diode currents are positive. The inner reference does not call
production inversion, MNA assembly, or Newton helpers.

The golden values are `V≈0.48714634760176523 V`, `I_D1≈0.138607108668363 mA`,
`I_D2≈5.673369928988405 µA`, `I_R1≈0.212853652398235 mA`, and
`I_R2≈−68.5731738008826 µA`. Under the circuit's positive-to-negative source
current convention, V1 supplies current and V2 absorbs it.

## Checks and limitations

The regression checks hard-coded golden values, every node and branch value,
both source voltage constraints, source/diode directions, each source-node
KCL row, shared-node KCL, and the original-equation componentwise backward
error. It tests both component insertion orders and default/explicit
50-update solves. Scalar bisection bounds are `2e−15 V` and `2e−18 A`; the
solver comparisons use `2e−12 V` and `2e−15 A`. The independent reference eta
must be `<=5e−15`; solver eta must be `<=1e−12`. These are numerical fixture
tolerances, not physical-uncertainty bounds.

The model is synthetic fixed-temperature Shockley behavior only. It does not
validate calibrated device ranges, reverse breakdown, charge storage,
temperature dependence, self-heating, thermal feedback, or general nonlinear
convergence. See the [numerical-methods derivation](../../numerical-methods.md#two-source-parallel-shockley-branches-with-series-resistance).

Fresh independent numerical/source review passed on the source SHA above; see
the [review report](source-review.md). No blocker or overclaim was found.

## Validation

- `cargo +1.97.1 test -p electrocad-circuit solves_two_source_parallel_series_resistance_diodes_against_bisection --lib` — 1 passed.
- `cargo +1.97.1 test -p electrocad-circuit --all-targets` — 102 circuit-library tests and 37 example tests passed.
- `cargo +1.97.1 clippy -p electrocad-circuit --all-targets -- -D warnings` — passed.
- `cargo +1.97.1 fmt --all -- --check` — passed.
- `cargo +1.97.1 build -p electrocad-circuit --all-targets` — passed.
- `git diff --check` — passed.
