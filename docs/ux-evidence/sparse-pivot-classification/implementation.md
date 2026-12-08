# Faer sparse-LU pivot classification audit

## Scope

This audit checks whether the pinned faer sparse-LU failure variant supports
classifying an MNA failure as structural singularity. It adds no numerical
rank algorithm and does not change matrix assembly, factorization, or solver
tolerances.

## Backend source and baseline observations

The workspace pins faer `0.24.4` (`Cargo.lock`). Its public
`LuError::SymbolicSingular { index }` documentation describes rank-deficient
symbolic structure, but the pinned implementation constructs that same
variant in both numeric factorization paths:

- `sparse/linalg/lu.rs:935` in the supernodal numeric pivot search;
- `sparse/linalg/lu.rs:1749` in the simplicial numeric pivot search.

Symbolic setup is a separate API: `factorize_symbolic_lu` at
`sparse/linalg/lu.rs:2190` returns `FaerError`. The circuit calls
`SparseColMat::sp_lu`, which combines setup and numeric factorization and does
not preserve which path produced `LuError::SymbolicSingular`.

Before changing the wrapper mapping, normal-path probes recorded these
outcomes:

| Matrix | Pattern / value properties | Observed result |
|---|---|---|
| `[[1,0],[0,0]]` | Structurally deficient: second column has no entries | `CircuitError::StructurallySingular { pivot: 1 }` |
| `[[1,1],[2,2]]` | Full stored pattern, exact value rank one | `CircuitError::NonFiniteSolution` |
| `[[1,1],[1,1]]` | Full stored pattern, exact value rank one | `CircuitError::NonFiniteSolution` |
| `[1] ⊕ [[1,1],[1,1]]` | Full structural rank, exact value rank two | `CircuitError::NonFiniteSolution` |
| `[[2,1],[1,0]]` | Sparse full structural and numerical rank | `Ok([2,-3])` |

The normal `sp_lu` path did not reproduce `SymbolicSingular` on the tested
full-pattern rank-deficient matrices. The source shows that the backend
variant itself is a numeric no-pivot outcome, however, and cannot justify a
general structural-rank claim.

## Error mapping change

The public circuit error is now `SparsePivotNotFound { pivot }`. Its message
reports the zero-based pivot index without assigning a structural or
value-dependent cause. The known deficient-pattern regression still checks
the exact pivot location. The distinct full-pattern test still reports
`NonFiniteSolution`; it does not infer numerical rank from that result.

The transient initial-state solve now wraps this generic pivot error in
`InitialStateSolveFailure`, rather than converting it to
`InitialStateUnderdetermined`. The latter label is not supported by the
ambiguous sparse-LU pivot result.

## Validation

- `cargo test -p electrocad-circuit --all-targets` — passed (99 library tests
  and 37 example tests).
- `cargo test --workspace --all-targets` — passed.
- `cargo check --workspace --all-targets` — passed.
- `cargo clippy -p electrocad-circuit --all-targets -- -D warnings` — passed.
- `cargo fmt --all -- --check` and `git diff --check` — passed.

## Limits

This fixes an unsupported error label; it does not classify structural rank,
numerical rank, nullspaces, conditioning, or forward error. Sparse rank and
conditioning diagnostics remain separate open work in the backlog. No
full-pattern numeric no-pivot fixture was found through the production
`sp_lu` path in this audit.
