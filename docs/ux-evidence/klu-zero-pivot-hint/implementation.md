# KLU first-zero-pivot hint

## Implemented behavior

The optional KLU adapter now exposes `KluSingularPivotHint` after a factor or
refactor call reports `KLU_SINGULAR`. It contains KLU's zero-based position of
the first zero diagonal entry in `U` and the corresponding original input
matrix column. The adapter checks the KLU status and validates both signed
indices against the matrix order before converting them to `usize`.

KLU 2.3.x's `klu.h` calls the underlying field `numerical_rank`, but documents
that it is **not a true rank estimate**: it is only the first zero-pivot
position. The Rust API deliberately calls this a pivot hint, not numerical
rank. It clears the previous hint at the beginning of every factor/refactor
attempt, including pre-FFI validation failures. Failed singular factors remain
unusable; the hint is diagnostic only.

## Reference cases

- A diagonal 2x2 CSC pattern with coefficients `[1, 0]` has exact structural
  rank 2 and a value-dependent zero pivot in original column 1. The test pins
  the zero-pivot position and input column, then confirms solve remains
  rejected.
- A 2x2 CSC pattern where both columns contain only row 0 has exact structural
  rank 1. The test checks the hint's indices are in range; it does not assume
  KLU's internal BTF/permutation ordering.
- A full-pattern coupled singular refactor returns a bounded hint and discards
  the unusable numeric factors. A subsequent nonsingular factorization and a
  rejected changed-pattern attempt confirm stale hints are cleared.

These fixtures verify KLU's reported location only. They do not establish exact
matrix rank, identify the circuit cause, or provide an error/conditioning
bound. General rank-revealing diagnostics remain open.

## Validation in this workspace

- `cargo fmt --all -- --check` — passed.
- `cargo check --manifest-path crates/circuit/klu-adapter/Cargo.toml --features klu --tests` — passed; the feature-enabled adapter and tests type-check.
- `cargo clippy --manifest-path crates/circuit/klu-adapter/Cargo.toml --features klu --tests -- -D warnings` — passed.
- `git diff --check` — passed.
- Runtime validation used the extracted Arch `suitesparse 7.14.1-1` package (KLU 2.3.6) at `/tmp/electrocad-suitesparse-7.14.1-1`; its archive SHA-256 is recorded in [the solver evaluation](../../mna-solver-evaluation.md). The package was not installed system-wide. Command:

  ```sh
  env \
    SUITESPARSE_INCLUDE_DIR=/tmp/electrocad-suitesparse-7.14.1-1/usr/include/suitesparse \
    SUITESPARSE_LIBRARY_DIR=/tmp/electrocad-suitesparse-7.14.1-1/usr/lib \
    LD_LIBRARY_PATH=/tmp/electrocad-suitesparse-7.14.1-1/usr/lib \
    cargo test --manifest-path crates/circuit/klu-adapter/Cargo.toml --features klu
  ```

  Result: **20 passed, 0 failed**; doc-tests: 0 tests. This runtime check uses
  bindings generated against the extracted headers and their matching local
  libraries. Cross-platform ABI and packaging validation remain open.

The pinned `suitesparse_sys 0.1.4` generated binding exposes `klu_common`
status and pivot fields; the matching KLU header documents status 1 as
`KLU_SINGULAR`, `numerical_rank` as the first zero-pivot position, and
`singular_col` as the corresponding original matrix column.
