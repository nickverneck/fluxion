# Faer symbolic LU reuse implementation

Date: 2026-12-04
Scope: opt-in experiment in `sparse_rc_ladder_bakeoff`; no production solver changes.

## Implementation

The example now measures faer 0.24.4 in three modes on each of the five
backward-Euler RC ladder time steps:

- `one_shot` calls `sp_lu()` and times its combined symbolic and numeric
  factorization as `one_shot_ms`.
- `fresh_explicit_phases` calls `SymbolicLu::try_new`,
  `Lu::try_new_with_symbolic`, then solve, and reports symbolic, numeric, and
  solve times separately.
- `same_pattern_symbolic_reuse_step` analyzes the base matrix once per
  repetition, then reuses the `SymbolicLu` for the five target matrices. Before
  each numeric factorization it requires exact equality of dimension, CSC
  column pointers, and row indices. Each target still receives a new faer
  numeric LU factorization and new partial-pivot selection. This is symbolic
  analysis reuse only; it is not KLU's fixed-pivot `klu_refactor` operation.

The five per-target reuse rows report their own conversion, numeric factor,
solve, and workflow times. A separate `dt_s=sequence` summary reports the
once-per-repetition symbolic analysis time, aggregate base-and-target CSC
conversion time, and end-to-end five-target workflow time. This keeps the
shared analysis visible without charging it to every target row. Per-target
phase medians are independent medians; they are not expected to sum exactly to
the measured workflow median.

Every result is checked against the existing closed-form solution for the
assembled backward-Euler equations and the original mixed-unit CSC rows. All
paths require finite values, componentwise backward error `eta <= 1e-12`,
maximum node-voltage error `<= 1e-10 V`, and source-current error
`<= 1e-13 A`. These are fixture gates, not general solver error bounds.

Tests cover every swept time step, compare one-shot, explicit-fresh, and reused
solutions against the analytic result and each other, reject a changed CSC row
pattern with unchanged dimension and nnz, and verify matrix values actually
change over the sweep. Timings are not asserted in tests.

## Validation and timing observation

Command:

```sh
cargo +1.97.1 run --release -p electrocad-circuit \
  --example sparse_rc_ladder_bakeoff -- --repetitions 101
```

Environment: Linux x86_64, Rust 1.97.1, AMD Ryzen 7 2700X, standard Cargo
release profile. The run was not CPU-pinned. All five time steps passed for
faer one-shot, explicit-fresh, symbolic-reuse, and rsparse. Maximum reported
componentwise backward error was `1.085e-16`, maximum node-voltage error was
`2.665e-15 V`, and maximum source-current error was `2.603e-18 A`.

The raw 101-repetition output is retained as
[`faer-symbolic-reuse-101.csv`](faer-symbolic-reuse-101.csv); it contains 22
rows including the header, with 21 fields per row.

The observed medians were on the order of microseconds: explicit symbolic
analysis was `1.020–1.030 us` per target, explicit numeric factorization was
`0.930–0.950 us`, and solve was `0.270 us`. Reuse numeric factorization was
`0.960–1.040 us` per target. The one-shot combined factorization was
`1.970–2.100 us`. Per-target explicit-fresh workflow totals were
`2.770–2.820 us`; reuse-step totals, which exclude the shared symbolic
analysis, were `1.790–1.840 us`. The whole five-target reuse sequence reported
`1.040 us` for its one-time symbolic analysis, `1.880 us` aggregate matrix
conversion, and `11.140 us` workflow total.

This five-unknown fixture is too small for a performance conclusion. The
measurements are sensitive to timer and scheduler noise, and they do not
establish a general faer speedup, numeric-refactor advantage, or production
backend preference. They only confirm that the public faer symbolic and
numeric phases can be exercised independently while preserving the reference
gates.

The optional KLU feature was not run in this environment: the prior temporary
SuiteSparse extraction is absent under `/tmp`, and `pkg-config` cannot locate
KLU. Existing KLU measurements in the evaluation document remain historical
local evidence from the environment in which SuiteSparse was available.
