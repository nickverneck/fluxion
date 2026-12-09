# Nonlinear Newton Failure Diagnostics

## Scope

- `crates/circuit/src/lib.rs` SHA-256: `7c5ceb1eaf78cedb4333b128acc747f5f4abefced76f1f0aa686b3487ccf1212`
- `crates/circuit/src/transient.rs` SHA-256: `0c79c1906f2d0c6aa151b0240650906396a12c19061cdde7ea73eb7efd827a17`

`DcNewtonDidNotConverge` and `DcNewtonLineSearchFailed` retain their existing
failure classes and top-level iteration and backward-error fields. Each now
carries `DcNewtonFailureDiagnostics`, which reports accepted Newton progress
and configured convergence tolerances. Line-search failure payloads also carry
the trial count, last attempted step scale, and configured backtracking limit.
An iteration-limit error explicitly has no line-search diagnostic.

Voltage update values and tolerances are in volts; ideal voltage-source branch
current updates and tolerances are in amperes. The componentwise
backward-error tolerance is dimensionless and applies to the original
nonlinear equations. Update fields are `None` when the line search fails before
any candidate is accepted. These are diagnostics only: a failed iterate is
not returned as a solution, and no convergence decision or physical model was
changed. Backward-Euler transient errors preserve the corresponding DC
diagnostic payload while identifying their transient context.

The payload does not infer matrix rank, identify singularity, prove that no
root exists, or distinguish nonconvergence from nonexistence. In particular,
an exact reverse Shockley endpoint remains a generic iteration-limit failure;
its no-finite-root property follows independently from the stated equation.

## Reproduced failure paths

- A one-update Shockley solve returns `DcNewtonDidNotConverge` with a recorded
  last accepted voltage and current update, configured tolerances, the
  top-level componentwise backward error, and no line-search record.
- The exact reverse-current endpoint returns the same generic iteration-limit
  class after 50 updates. The diagnostic does not call it rootless.
- A deterministic first-iteration line-search failure is induced on the
  established series-diode fixture with a `1e-20 V` maximum Newton voltage
  step and one allowed backtracking step. Both candidate trials are rejected
  without an accepted update, and the error reports their count and final
  scale. This exercises diagnostics without changing solver decisions.
- The transient wrapper test verifies that the same line-search diagnostics
  survive conversion to the transient error variant. A separate one-update
  transient case pins `NonlinearDidNotConverge` and verifies that the iteration
  limit class and configured tolerances survive wrapper conversion.

## Validation record

The focused line-search, exact-endpoint, and transient-wrapper tests passed.
After formatting, the focused line-search diagnostic test passed again, and
strict Clippy across circuit all-targets, `cargo fmt --all -- --check`, and
`git diff --check` passed. After reclaiming space, the complete circuit library
suite passed 103/103. Workspace validation and circuit `--all-targets` tests
could not complete: both exhausted the root filesystem while Cargo was
writing build artifacts (`No space left on device`, followed in one linker
invocation by `Bus error`). These are resource failures, not code failures.
The parent coordinator reclaimed 2.1 GiB of generated circuit artifacts; a
full workspace test/build was not rerun because only 1.6 GiB was available.

Fresh independent source review passed on both source hashes above; see the
[review report](source-review.md).
