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

## Exact reverse endpoint regression

The endpoint regression uses the same diode and sink orientations and
parameters, with `Isink=Is=1e-12 A`. Its equation is
`Is*expm1(V/VT)+Is=0`, equivalently `Is*exp(V/VT)=0`; it has no finite real
root. Before adding cancellation-aware residual and tangent arithmetic, the
focused baseline test showed that the solver did not return a finite
successful operating point. The exact pre-change output was:

```text
exact reverse endpoint solve: Err(DcNewtonLineSearchFailed { iteration: 37, backward_error: 1.0097419586828954e-16 })
test tests::reverse_saturation_current_endpoint_does_not_have_a_finite_root ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 88 filtered out
```

At the negative-bias plateau, binary64 `expm1(V/VT)` can round to exactly
`-1`. The baseline's reported componentwise residual alone
(`1.0097419586828954e-16`) was below its configured tolerance and was not
proof of a root. A fresh independent numerical/source review approved the
endpoint equation, signs, test assertion, and diagnostic limits with no
blockers. The follow-up below records the corrected current behavior.

## Endpoint baseline validation before arithmetic correction

Immediately after adding the endpoint regression and before solver-source
changes, validation in `/home/nick/dev/fluxion` completed:

- `cargo test -p electrocad-circuit reverse_saturation_current -- --nocapture` — 2 passed, 0 failed, 87 filtered out; includes the `f=1` diagnostic and the `f=0.9,0.99,0.999` finite references.
- `cargo test -p electrocad-circuit --all-targets` — 89 circuit library tests and 37 example tests passed; 126 passed, 0 failed. The profile example has no tests.
- `cargo clippy -p electrocad-circuit --all-targets -- -D warnings` — passed with no warnings.
- `cargo check --workspace --all-targets` — passed.
- `cargo fmt --all -- --check` — passed.
- `git diff --check` — passed.

## Validation

Commands were run in `/home/nick/dev/fluxion`:

- `cargo fmt --all` — completed successfully.
- `cargo test -p electrocad-circuit solves_reverse_saturation_current_source_shockley_against_inverse_law -- --nocapture` — 1 passed, 0 failed; 87 filtered out.
- `cargo test -p electrocad-circuit --all-targets` — 89 circuit library tests passed; 37 example tests passed (8 sparse RC ladder, 6 sparse RC transient, 5 sparse two-pole RC, 5 sparse series RLC, and 13 sparse solver bake-off). Total: 126 passed, 0 failed; the profile example has no tests.
- `cargo clippy -p electrocad-circuit --all-targets -- -D warnings` — passed with no warnings.
- `cargo check --workspace --all-targets` — passed for all workspace targets.
- `cargo fmt --all -- --check` — passed.
- `git diff --check` — passed.

The original finite-reference focused-test invocation stopped during Rust compilation with
`E0689` because the tuple values used with `ln_1p`, `exp_m1`, and `exp` had an
ambiguous float type. Explicitly typing the test reference cases as
`[(f64, f64); 3]` resolved it. The focused finite test then passed.

## Near-asymptote cancellation-aware update

A baseline sweep used the exact stored `Isink` values and the independent
`ΔI=Is-Isink`, `V=VT*ln(ΔI/Is)` reference. Before this change, finite cases
returned a small backward error but had increasing forward voltage error:
`−2.17115214695695613e-12 V` at relative gap
`9.99999999971420004e-7`, `−2.66e-10 V` at `1e-9`,
`−8.09e-7 V` at `1e-12`, and `+3.01e-4 V` at `9.90e-15`. For the adjacent
representable sink below `Is` (`9.99999999999999778e-13 A`), which still has a
finite root at `−0.934252998281996594 V`, the baseline returned
`DcNewtonLineSearchFailed` at iteration 38 with reported backward error zero.
At the first gap, both diode-first and sink-first insertion orders returned
the same `−0.357158575996900263 V` result, so the `−2.17115214695695613e-12 V`
error was not an ordering difference.
This was cancellation in the branch-current and tangent-intercept arithmetic,
not a missing mathematical root.

For zero series resistance and reverse junction exponent `x=V/(nVT)<-1`,
the ideal current and Newton tangent equivalent current are represented as
separate terms:

```text
I = −Is + Is*exp(x)
I − gV = −Is + Is*exp(x)*(1−x)
```

Compensated per-row sums preserve the small exponential correction through
both original KCL residual evaluation and tangent RHS assembly. The series-
resistance transformed intercept and positive-bias evaluation remain on
their existing paths. No Shockley law, step cap, merit rule, tolerance, or
convergence policy changed.

The fresh review also caught loss near zero bias: for `Is=1e-12 A`,
`exp(ln(Is))` evaluates to `1.000000000000001e-12 A`, and adding a small
negative `x≈−1e-17` to `ln(Is)` can round `x` away entirely. The split/log
path is now restricted to `x<-1`; at exactly `x=0`, both exponential terms
are set directly to the stored `Is`; for `−1<=x<0`, the solver keeps direct
`expm1` current and the existing tangent path. A no-source/no-load diode test
asserts exact zero voltage, branch current, and backward error. A direct
small-negative-bias residual test checks the negative `~1e-29 A` current, and
a separate one-node sink case (`Isink=Is*1e-17 A`) recovers the inverse root
`−2.58519997864355373e−19 V` within `1e-33 V` in both element orders and
default/explicit 50-update paths, with branch/KCL errors bounded by
`0.25*Isink`.

The new finite-root regression covers relative gaps from `9.9999999997142e-7`
through `2.01948391736579022e-16` (the adjacent f64 below `Is`). Every case
passes the independent root within `2e-12 V`, with both element orders,
default and explicit 50-update solves, branch signs, `0.25*ΔI` KCL bounds,
and componentwise backward error `<=1e-12`. A second direct regression probes
`1 µV` above the root at `ΔI/Is≈1e-12`: the exact rearranged KCL residual is
below half an ulp of `Is`, below the resolution of plain f64 branch-current
cancellation. The compensated residual remains positive and matches the
independently arranged equation within eight relative machine epsilons of its
exponential-current term. The tangent target is within `1e-9 V` of the
independent root.

After this change the exact `Isink=Is` case still does not report a finite
solution. It now returns
`DcNewtonDidNotConverge { iterations: 50, backward_error: 9.643749239813843e-23 }`;
the equation itself, rather than the generic solver error, establishes that
no finite root exists.

```text
exact reverse endpoint solve: Err(DcNewtonDidNotConverge { iterations: 50, backward_error: 9.643749239813843e-23 })
```

## Final validation

After the solver arithmetic, regressions, and documentation updates:

- `cargo test -p electrocad-circuit --all-targets` — 94 library tests and 37 example tests passed; 131 passed, 0 failed. The profile example has no tests.
- `cargo test --workspace` — passed for all workspace library, binary, and documentation tests.
- `cargo clippy -p electrocad-circuit --all-targets -- -D warnings` — passed with no warnings.
- `cargo check --workspace --all-targets` — passed.
- `cargo fmt --all -- --check` — passed.
- `git diff --check` — passed.

A fresh independent numerical/source review approved the cancellation-aware
current/tangent signs, compensated row sums, zero/near-zero regime split,
finite-root tolerances, endpoint behavior, and documented scope with no
blockers. The `x=-1` split boundary is a conservative regime choice, not a
general nonlinear accuracy guarantee.
