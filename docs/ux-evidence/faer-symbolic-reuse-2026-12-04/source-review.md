# Independent faer symbolic-reuse source review

Date: 2026-12-04
Scope: `crates/circuit/examples/sparse_rc_ladder_bakeoff.rs`, its output format,
and the accompanying solver documentation.

## Review result

No source blockers were found. The reused faer path checks matrix dimension,
CSC column pointers, and row indices before each numeric factorization. The
pattern check is not reduced to equal dimensions or nonzero counts. Every
one-shot, explicit-phase, and reused solution is checked against the analytic
RC-ladder state and the original mixed-unit CSC rows; the independent
componentwise backward-error, voltage, and source-current gates remain in
place. The altered-row test keeps dimension and `nnz` fixed and confirms that
the reuse path rejects the input before numeric factorization.

The per-target reused workflow timer starts before the exact-pattern guard and
ends after reference/residual checking. The sequence summary reports its single
symbolic analysis and elapsed complete five-target workflow separately. The
raw 101-repetition CSV and both documentation summaries agree on the reported
phase values and error maxima. One-repetition release output parsed as 22 rows
including the header, each with 21 fields.

## Independent validation

- `cargo +1.97.1 test -p electrocad-circuit --example sparse_rc_ladder_bakeoff`: 8 tests passed.
- `cargo +1.97.1 clippy -p electrocad-circuit --example sparse_rc_ladder_bakeoff -- -D warnings`: passed.
- One-repetition release harness and CSV row/column parsing: passed.
- The implementation report records the 101-repetition release run and the
  focused crate test, format, and Clippy results.

No dedicated automated CSV shape regression is present; current shape
verification is via the release artifact and independent parser. Optional KLU
feature linking was unavailable because SuiteSparse shared libraries were not
installed in this environment.
