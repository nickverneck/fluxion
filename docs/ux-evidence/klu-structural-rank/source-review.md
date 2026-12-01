# KLU structural-rank source review

**Review scope:** Independent source and numerical review of the opt-in
`KluSession::structural_rank` accessor and its documentation. No source or
backlog changes were made as part of this review.

## Findings

- **Binding field and ABI:** `suitesparse_sys = 0.1.4` generates its bindings
  from the selected SuiteSparse headers. The generated `#[repr(C)]
  klu_symbolic` has `structural_rank: i32`; its generated layout checks place
  the field at byte offset 92 in a 96-byte struct. The local SuiteSparse 7.14.1
  `klu.h` declares this member as `int32_t`, documents `-1` as unavailable,
  `n` as full structural rank, and `0..n-1` as deficient. This matches the
  adapter's signed range checks and read. The local runtime reported KLU 2.3.6.
  The adapter uses the 32-bit KLU API consistently with its checked `c_int`
  CSC indices.
- **BTF and availability:** `KluSession::new` calls `klu_defaults`, then sets
  `common.btf = 1` before analysis. KLU's `klu_analyze` source initializes the
  field unavailable and fills it through `BTF_order`/maximum-transversal when
  BTF is requested. The default `maxwork` is zero (unlimited), so the local
  configuration does not cap the matching search. Analysis must return a
  non-null symbolic object with successful status before the accessor proceeds.
- **Pattern and lifetime checks:** The accessor checks matrix dimension,
  successful symbolic analysis, and exact equality of the analyzed and queried
  CSC column pointers and row indices before dereferencing the owned symbolic
  pointer. Values are intentionally excluded from pattern equality, so a
  same-pattern query can vary coefficients (including stored zeros) without
  changing this pattern-only result. Negative/unavailable and out-of-range
  values are rejected before conversion to `usize`.
- **Numerical meaning and docs:** The implementation and `docs/mna-solver-evaluation.md`
  describe this as KLU's BTF maximum-transversal structural rank, derived from
  stored CSC positions. The docs correctly call it an upper bound on numerical
  rank and explicitly say it does not diagnose value-dependent singularity or
  redundant ideal-source constraints, and does not replace numeric
  factorization status, conditioning checks, or independent residual/backward-
  error validation. I found no claim that this returns exact numerical rank.
- **Tests:** Tests assert structural rank 2 for a diagonal 2x2 pattern and 1
  for a pattern where both columns have entries only in row 0. They also show
  that retaining the diagonal positions while changing coefficients to zero
  leaves the structural rank at 2, and reject calls before analysis or with a
  changed CSC pattern. Integer equality is appropriate for these exact
  combinatorial references.

## Validation run

Using the extracted local SuiteSparse 7.14.1 package, with its include, link,
and runtime-library paths set through `SUITESPARSE_INCLUDE_DIR`,
`SUITESPARSE_LIBRARY_DIR`, and `LD_LIBRARY_PATH`:

- `cargo test -p electrocad-klu-benchmark-adapter --features klu` — passed,
  17 tests.
- `cargo test -p electrocad-circuit --features klu-benchmark` — passed,
  29 tests.

## Scope limitation

The ABI check covers the locally generated binding and its matching local
headers/runtime library. A distributed build must continue to compile bindings
against headers compatible with the linked KLU runtime. This review does not
establish cross-platform packaging or validate arbitrary system-library
combinations.
