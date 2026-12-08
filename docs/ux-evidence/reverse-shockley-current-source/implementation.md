# Reverse-side Shockley current-source reference — implementation report

## Scope

Added one test-only DC reference in
[`crates/circuit/src/lib.rs`](../../../crates/circuit/src/lib.rs). One
non-ground node connects an ideal fixed-`300 K` Shockley diode and an ideal
current sink to ground, both oriented node-to-ground. The diode uses
`Is=1e-12 A` and `n=1`; the sink current is `f*Is` for `f=[0.9,0.99,0.999]`.
The test runs default and explicit `max_iterations=50` solves with both
component insertion orders.

The independent inverse reference is

```text
ID = Is*expm1(V/VT)
ID + Isink = 0
Isink = f*Is
V = VT*ln1p(-f), for 0 < f < 1
VT = 8.617333262145179e-5 V/K * 300 K
```

The pinned roots are `−0.0595264293323317 V` (`f=0.9`),
`−0.119052858664663 V` (`f=0.99`), and `−0.178579287996995 V` (`f=0.999`).
The corresponding diode/sink branch currents are `−f*Is` and `+f*Is`; the
zero-bias-to-root diode tangent ratio is
`g(V)/g(0)=exp(V/VT)=1-f`, or `0.1`, `0.01`, and `0.001`.

The test checks the inverse-law values before solving, then node voltage,
branch signs and currents, the signed one-node KCL sum, matrix order, and the
solver's original-equation componentwise backward error `<=1e-12`. The
golden-root tolerance is `2e-15 V`; solved node voltage uses `2e-12 V`. The
branch and KCL absolute bound is `3e-24 A`, which is `3e-12` relative to the
`1e-12 A` saturation-current scale. That leaves room for binary64 exponential
and current-rounding noise while still resolving the pA-scale branch values;
it does not use a milliampere-scale allowance.

This is only the ideal fixed-temperature, no-breakdown Shockley law near its
reverse-current asymptote. `f=1` has no finite root, so the sweep ends at
`f=0.999`. The reference does not validate real-device breakdown or leakage,
charge storage, series resistance, temperature dependence, self-heating, or
general nonlinear convergence. No solver policy, production API, dependency,
or UI changed. Fresh independent numerical review approved the inverse roots,
branch signs, KCL, finite-root limit, pA-scale tolerances, and model limits
with no blockers; see the [source review](source-review.md). The explicit
50-update call matches the current default cap and therefore exercises the
explicit-options API path, not a distinct iteration budget.

## Validation

Commands were run in `/home/nick/dev/fluxion`:

- `cargo fmt --all` — completed successfully.
- `cargo test -p electrocad-circuit solves_reverse_saturation_current_source_shockley_against_inverse_law -- --nocapture` — 1 passed, 0 failed; 87 filtered out.
- `cargo test -p electrocad-circuit --all-targets` — 88 circuit library tests passed; 37 example tests passed (8 sparse RC ladder, 6 sparse RC transient, 5 sparse two-pole RC, 5 sparse series RLC, and 13 sparse solver bake-off). Total: 125 passed, 0 failed; the profile example has no tests.
- `cargo clippy -p electrocad-circuit --all-targets -- -D warnings` — passed with no warnings.
- `cargo check --workspace --all-targets` — passed for all workspace targets.
- `cargo fmt --all -- --check` — passed.
- `git diff --check` — passed.

The first focused-test invocation stopped during Rust compilation with
`E0689` because the tuple values used with `ln_1p`, `exp_m1`, and `exp` had an
ambiguous float type. Explicitly typing the test reference cases as
`[(f64, f64); 3]` resolved it. The focused test then passed, and no solver
convergence failure occurred.
