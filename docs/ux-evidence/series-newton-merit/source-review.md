# Frozen unit-aware Newton merit review

**Scope:** Fresh independent source and numerical review of the frozen residual-scale merit added to the nonlinear DC Newton line search. The reviewer did not modify product source or numerical-methods content.

## Findings

The implementation retains the previous RMS componentwise backward-error merit as an acceptance path and adds an RMS of original-equation residuals divided by scales frozen from the initial state. MNA node KCL rows are grouped in amperes; appended ideal-voltage-source rows are grouped in volts. A zero-scale row inherits the maximum scale from its own unit group; an entirely zero group uses one SI unit. This is a step-selection merit only.

The success path still requires the maximum componentwise backward error on the original nonlinear equations to meet tolerance and both voltage and current state-update sizes to meet their configured limits. A one-update series-diode case continues to return nonconvergence. I found no path where a non-finite metric could satisfy the final componentwise tolerance. Trial normalization overflow is rejected and backtracked; invalid frozen scales are rejected before iteration. Length mismatches are explicitly rejected by the metric/scaling helpers. The stable RMS normalizes by the largest magnitude before summing squares.

The group fallback and unit interpretation follow the current MNA row layout: node equations precede voltage-source constraints. This assumption is local to the current solver implementation and must be updated if row ordering changes. A wholly zero group uses a numerical 1 A or 1 V merit scale, not a physical tolerance or error bound.

## Independent circuit references

I independently recomputed the inverse-Shockley series-current roots with a separate Python binary64 `math.log1p` bisection using 200 iterations. For `Is/n = (1e-12 A, 1)` and `(2e-12 A, 1.1)` at 300 K:

| Source | Series resistance | Reference current | Diode drops | KVL residual |
|---:|---:|---:|---:|---:|
| 1.5 V | 1 kΩ | 0.4393164343134727 mA | 0.5144736811723721 V, 0.5462098845141554 V | < 1e-15 V |
| 0.7 V | 100 kΩ | 0.31828540346317146 µA | 0.3275631119758660 V, 0.3406083476778169 V | 1.11e-16 V |
| 48 V | 1 MΩ | 47.060586783962118 µA | 0.4567258953684815 V, 0.4826873206694129 V | 7.11e-15 V |
| 48 V | 10 MΩ | 4.718544841986736 µA | 0.3972679709267370 V, 0.4172836092059128 V | 7.11e-15 V |

The code's finite brackets `[0 A, Vs/R]` have negative residual at zero current and positive residual at the upper endpoint; the loop equation is monotone for nonnegative current. The circuit tests compare both junction voltages and all series branch currents, including negative source current under the declared positive-terminal-to-negative-terminal convention. They cover default and explicit 50-update solves, reversed element insertion, and the original componentwise residual gate. The one-update control checks explicit nonconvergence.

## Validation

Commands rerun independently during review:

- `cargo test -p electrocad-circuit solves_mismatched_series_shockley_strings_against_current_bisection` — 1 passed.
- `cargo test -p electrocad-circuit` — 54 passed, 0 failed.
- `cargo clippy -p electrocad-circuit --all-targets -- -D warnings` — passed.
- `cargo fmt --all --check` — passed.
- `cargo check --workspace --all-targets` — passed.
- `git diff --check` — passed.

## Caveats

The merit can favor progress on larger rows over smaller rows; the unchanged componentwise final gate prevents that from becoming a success criterion. The tested chain and four resistive operating points do not establish broad nonlinear convergence for other topologies or events. The model remains fixed-temperature ideal Shockley DC analysis and excludes breakdown, junction charge, series resistance, temperature-dependent parameters, self-heating, and transient diode behavior.

The open P2 #5 backlog sentence still describes the documented references as only parallel-diode fixtures; the series reference above makes that wording stale. The root coordinator was notified to correct it.
