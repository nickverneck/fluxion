# KLU first-zero-pivot hint source review

**Review scope:** Independent review of the opt-in KLU singular-pivot hint,
its tests, and solver documentation. No production source was changed during
this review.

## Findings

- **KLU semantics:** The pinned `suitesparse_sys 0.1.4` vendor header describes
  `numerical_rank` as the position of the first zero `U(k,k)` pivot and
  explicitly says it is not a true rank estimate. It describes `singular_col`
  as the corresponding original matrix column. Factor and refactor source set
  those fields when they report `KLU_SINGULAR`. The adapter names its result a
  pivot hint and does not imply an exact matrix rank.
- **Status and indices:** The binding exposes `common.status`,
  `numerical_rank`, and `singular_col` using the expected C integer fields.
  The adapter accepts only KLU status 1, rejects negative sentinel values via
  checked `usize` conversion, and bounds both indices by the matrix order.
  The status constant matches the bundled KLU header's `KLU_SINGULAR` value.
- **State and failed factors:** Each factor/refactor attempt clears the stored
  hint before matrix validation or FFI. A newly reported singular status
  captures a hint before the refactor path frees damaged numeric factors.
  `factor` and `refactor` still return errors on singularity, and solve remains
  unavailable after failure. A failed pre-FFI attempt cannot expose a stale
  hint.
- **Reference tests:** The diagonal 2x2 pattern with coefficients `[1, 0]`
  keeps structural rank 2 but produces a value-dependent zero pivot; its exact
  expected pivot position and original column are pinned. The pattern with
  both columns supported only in row 0 has structural rank 1; its test checks
  the reported indices are in range without depending on BTF ordering. The
  coupled singular refactor test checks hint capture and unusable factors. A
  further test checks clearing after rejected and successful later factor
  attempts.
- **Documentation:** `docs/mna-solver-evaluation.md`, the implementation note,
  and backlog P2 #4 consistently limit this to failure localization. They keep
  general rank-revealing diagnostics, broader circuit evidence, and
  cross-platform FFI packaging open. I found no unsupported physical or
  numerical claim.

No source or documentation blockers found.

## Validation run

The first review pass type-checked the feature-enabled adapter and passed strict
Clippy, but could not link its runtime tests because SuiteSparse libraries were
not then present. The review gap was closed by extracting the exact Arch
`suitesparse 7.14.1-1` package documented in `mna-solver-evaluation.md` to
`/tmp/electrocad-suitesparse-7.14.1-1` (archive SHA-256
`f5f72345fda7f6b58ae250c984b4037d041877b8f49fcedf1c9c7e0d9eaccb45`). With
that package's library path configured:

- `cargo test --manifest-path crates/circuit/klu-adapter/Cargo.toml --features klu` — passed, 20 tests.
- `cargo test -p electrocad-circuit --features klu-benchmark` — passed, 55 tests.
- Feature-enabled Clippy across all targets with `-D warnings` — passed.
- Formatting and `git diff --check` — passed.

The local SuiteSparse 7.14.1/KLU 2.3.6 runtime now validates the hint behavior,
including singular factor/refactor paths. This remains a Linux-local result;
cross-platform ABI and packaging validation are still open.
