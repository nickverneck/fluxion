# Test-only dense SVD effective-rank study

## Scope

This test-only study demonstrates how a user-declared singular-value cutoff
changes an effective-rank classification for a tiny resistor nodal matrix. It
does not add a production rank diagnostic, dependency, or dense path to the
sparse circuit solver.

## Matrix and units

Two nodes are joined by an edge conductance `G`; each node also has a shunt
conductance `εG` to ground. The physical nodal conductance matrix is

```text
G * [[1+ε, -1],
     [-1, 1+ε]]
```

Before normalization, its entries are in siemens, its KCL rows are in amperes,
and its unknowns are node voltages in volts. The test divides the matrix by
`G` (1 S in the fixture), giving a dimensionless matrix. This is a 2×2 nodal
conductance block, not augmented mixed-unit MNA.

For the diagonal `a` actually stored in binary64, the symmetric matrix has
analytic singular values `a+1` and `a−1`, with `a=1+ε`. The test compares
faer's descending dense-SVD values to these stored-coefficient references.

## Results and limits

- Exact zero shunt gives singular values `2` and `0`, and effective rank 1 at
  relative cutoff `1e−12`.
- Nominal shunt fraction `1e−8` stores `a−1 = 9.9999999392252903e−9`; the
  small-to-large singular-value ratio is `4.9999999446126456e−9`. Effective
  rank is 2 at `1e−10` and 1 at `1e−8` relative cutoff.
- Nominal shunt fraction `1e−16` rounds out of `1+ε` in binary64. The stored
  matrix therefore has `a−1=0` and effective rank 1 at `1e−12`.

The “rank” here is explicitly threshold-defined and scale-dependent. These
fixtures demonstrate the cutoff decision and the need to use stored
coefficients; they do not prove mathematical rank, identify general sparse
nullspaces, certify conditioning, or justify densifying production MNA.

## Validation

- `cargo test -p electrocad-circuit dense_svd_effective_rank_depends_on_declared_relative_cutoff -- --nocapture` — 1 passed.
- `cargo test -p electrocad-circuit --all-targets` — 100 library tests and 37 example tests passed.
- `cargo test --workspace --all-targets` — passed.
- `cargo check --workspace --all-targets` — passed.
- `cargo clippy -p electrocad-circuit --all-targets -- -D warnings` — passed.
- `cargo fmt --all -- --check` and `git diff --check` — passed.
