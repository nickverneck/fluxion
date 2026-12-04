# Faer symbolic LU reuse feasibility

## Recommendation

Add an opt-in same-pattern symbolic-analysis reuse arm to
`crates/circuit/examples/sparse_rc_ladder_bakeoff.rs`. This is a safe,
well-scoped P2 #4 experiment with the current faer pin (`=0.24.4`). The RC
ladder is preferable to the new bridge for this comparison: its existing
backward-Euler time-step sweep changes matrix values, preserves an exact CSC
pattern, has a closed-form solution for every step size, and already has a KLU
fresh/refactor comparison.

This should measure reuse of *symbolic analysis only*. Faer must still perform
a fresh numeric factorization, including fresh row pivoting, for each changed
matrix. Do not describe the faer path as numeric refactorization or compare it
as though it had KLU's fixed-pivot `klu_refactor` behavior.

## Pinned public API

The workspace pins `faer = "=0.24.4"` in `crates/circuit/Cargo.toml`. The
crate source is available locally under Cargo's registry cache. Its public
high-level API is:

```rust
use faer::sparse::linalg::solvers::{Lu, SymbolicLu};

let symbolic = SymbolicLu::<usize>::try_new(base_matrix.symbolic())?;
let numeric = Lu::try_new_with_symbolic(symbolic.clone(), target_matrix.as_ref())?;
let solution = numeric.solve(&rhs);
```

`SymbolicLu::try_new(SymbolicSparseColMatRef)` performs symbolic LU analysis.
`Lu::try_new_with_symbolic(SymbolicLu, SparseColMatRef)` performs numeric LU
factorization using that analysis. Its API documentation explicitly requires
the matrix to have the same sparsity pattern as the matrix used to create the
symbolic object. `SymbolicLu` is cloneable; the wrapper stores its internals in
an `Arc`, so cloning it for each numeric factorization does not recompute the
ordering. `Solve` from `faer::linalg::solvers` supplies the solve operation.

The existing one-shot `matrix.sp_lu()` implementation itself calls
`SymbolicLu::try_new` followed by `Lu::try_new_with_symbolic`, so these are the
same faer LU path with its phases exposed. The source also exposes a lower-level
API at `faer::sparse::linalg::lu`: `factorize_symbolic_lu`, `LuSymbolicParams`,
`NumericLu`, `factorize_numeric_lu_scratch`, and
`SymbolicLu::factorize_numeric_lu`. That API permits retaining a mutable
`NumericLu` allocation and selecting `Par::Seq`, but requires caller-managed
`MemStack` scratch. It is unnecessary for the first experiment and would mix
numeric object/scratch reuse into the symbolic-reuse question.

Faer's numeric factorization invokes its partial-pivoting numeric LU routine
on each call. This differs materially from KLU `klu_refactor`: faer reuses the
fill-reducing symbolic ordering but chooses numeric row pivots again, whereas
KLU's refactor keeps its existing pivot order and needs stability diagnostics
and a fallback policy.

## Suitable fixture and invariants

`sparse_rc_ladder_bakeoff.rs` already supplies the needed cases:

- Unknowns are `[Vsource, V1, V2, V3, Isource]`; the matrix is 5×5 with 12 CSC
  entries.
- The base step is `INITIAL_DT_S = 1e-3`; target steps are `1e-4`, `2.5e-4`,
  `1e-3`, `4e-3`, and `1e-2` seconds.
- Changing `dt` changes the three backward-Euler capacitor conductances and
  diagonal coefficients. The CSC column pointers and row indices remain the
  same. In this fixture all stored entries remain nonzero.
- `ensure_same_pattern(base, target)` already checks dimension, column
  pointers, and row indices before KLU refactor.

Require the same exact guard before every faer numeric factorization. The
invariant is equality of matrix dimensions, canonical CSC column pointers,
and row indices; values and RHS may change. Retain stored structural positions
even if a coefficient becomes zero in future fixtures. Do not use only equal
dimension or equal `nnz` as the pattern check: faer's safe API contract still
requires the caller to supply matching structure.

## Measurements and gates

For each target case, compare:

1. Existing faer one-shot (`sp_lu` plus solve), preserving its present result
   as a baseline.
2. Explicit fresh faer phases: analyze the target pattern, numeric-factor the
   target, and solve.
3. Faer symbolic reuse: analyze the base pattern once for a sequence, then
   numeric-factor and solve each target using clones of that same symbolic
   object.
4. Existing KLU fresh and `same_pattern_refactor_from_1ms` modes when the
   optional feature is enabled.

Time CSC conversion separately. For explicit faer paths, time symbolic
analysis, numeric factorization, and solve separately; also report an honest
workflow total. The current RC ladder example stores the entire `.sp_lu()`
elapsed duration in `Sample.numeric` and emits it under `numeric_ms`, even
though `.sp_lu()` includes symbolic *and* numeric factorization. Correct that
label as part of adding explicit phases (e.g. add `one_shot_ms`, with
`numeric_ms` reserved for `Lu::try_new_with_symbolic`). A symbolic object
shared across all five target steps should be built once per benchmark
repetition; report its one-time cost once and include it once in the sequence
workflow total, rather than charging it to every reused step or implying it
costs zero. Report per-step numeric and solve medians as well as the aggregate
sequence total. Short 5×5 timings are too small to justify a backend claim;
aggregate repeated sequences in release mode and present the result only as
fixture-specific evidence.

Keep the independent gates already used by `check_solution` for every path and
every target: finite solution, componentwise backward error
`eta <= 1e-12` on the original mixed-unit CSC rows, max node-voltage error
`<= 1e-10 V`, and source-current error `<= 1e-13 A`. The independent
backward-Euler ladder reference is derived from `alpha = R*C/dt` and
`D = 1 + 6 alpha + 5 alpha^2 + alpha^3`:

```text
V1 = Vs (1 + 3 alpha + alpha^2) / D
V2 = Vs (1 + alpha) / D
V3 = Vs / D
Is = -G (Vs - V1)
```

Do not accept agreement between fresh and reused solvers as a correctness
reference. Each output must pass the original-equation residual and the
closed-form state gates. Also compare fresh/reused solution vectors under the
same fixture gates to catch accidental differences in the two code paths.

## Tests to add

- For every `DT_SWEEP_S` target, verify the explicit fresh-phase and reused
  symbolic paths against the closed-form state and original CSC backward
  error.
- Verify faer one-shot, explicit fresh, and reused results agree within the
  existing per-fixture voltage/current gates.
- Verify the reuse path rejects a changed pattern before calling faer. Use a
  valid same-dimension, same-`nnz` altered row-index pattern so the test proves
  it does not merely check sizes.
- Preserve the current valid-pattern sweep test and add a check that the target
  values actually differ from the base for at least one step size.
- Keep timings out of assertions; run the release harness separately.

## Existing evidence and limits

The general `sparse_solver_bakeoff.rs` compares faer's current one-shot
`sp_lu` solve to rsparse and includes the hand-derived 12 V bridge; it does not
currently time faer symbolic analysis separately. `docs/mna-solver-evaluation.md`
records those one-shot comparisons and keeps faer as the provisional
production backend.

The RC ladder already reports KLU setup, symbolic, numeric, solve, and
same-pattern refactor phases separately, with the independent closed-form
ladder reference and row-wise residual. The optional KLU refactor mode analyzes
and factors the 1 ms base matrix before refactoring target values, while its
workflow total includes that setup work. The faer symbolic-reuse mode can
reuse the base analysis but must still perform a fresh numeric factorization
for each target; report the different algorithms accurately. Neither the
existing KLU result nor the proposed small RC case establishes general solver
performance or stability.

This is a benchmark/example experiment only. It should not introduce a
production caching abstraction, change production solver behavior, claim
topology invalidation is solved beyond the exact-pattern guard, or establish a
general speedup from a five-unknown circuit. Larger fixed-topology fixtures
are needed before drawing performance conclusions.

## Local API source locations

- `Cargo.lock`: pinned `faer 0.24.4`; `crates/circuit/Cargo.toml` pins it
  exactly.
- Cargo registry `faer-0.24.4/src/sparse/solvers.rs`: public
  `SymbolicLu::try_new` and `Lu::try_new_with_symbolic` wrappers and their
  same-pattern docs; `sp_lu()` delegates through both phases.
- Cargo registry `faer-0.24.4/src/sparse/linalg/lu.rs`: public low-level
  symbolic/numeric structs and methods; the numeric factor call dispatches to
  partial-pivoting factorization.
- Cargo registry `faer-0.24.4/src/sparse/linalg/mod.rs`: `lu` is a public
  module.
