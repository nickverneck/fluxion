# Typed MNA residual diagnostic

## Change

Added a public opt-in `evaluate_mna_residuals` diagnostic over caller-supplied
original sparse MNA rows. Callers provide row kinds in the unpermuted matrix
order and an explicit `MnaResidualTolerances` value. KCL rows use typed absolute
tolerances in amperes, voltage-constraint rows use typed absolute tolerances in
volts, and the relative term is dimensionless and bounded to `[0, 1]`.

For each row the diagnostic reports the signed `b - A*x` residual, its
componentwise scale `|b| + Σ|A_ij*x_j|`, the configured bound
`absolute(kind) + relative*scale`, the standard componentwise backward error,
and the mixed-tolerance result. It also reports the maximum eta and whether all
rows pass the mixed policy. The new result keeps the two criteria separate.

No absolute thresholds have production defaults. The utility is not called by
the DC, nonlinear DC, or transient solver acceptance paths, so their statuses
and `MAX_COMPONENTWISE_BACKWARD_ERROR` gate remain unchanged. The original eta
helper and the diagnostic now share row residual/scale accumulation. The
solver path skips diagnostic-only input scans; the public diagnostic validates
vector lengths, row indices, finite inputs, finite intermediate arithmetic,
nonnegative tolerances, and the documented relative-tolerance domain.

## Reference checks

- An exact all-zero KCL row and an exact all-zero voltage-constraint row have
  zero residual, zero eta, and pass a zero-tolerance diagnostic.
- A zero-source voltage row with `b = 0` and `A*x = 1.734723476e-15 V`
  reports signed residual `-1.734723476e-15 V` and unchanged `eta = 1`. The
  fixture-only `1e-12 V` absolute threshold passes the mixed diagnostic, while
  zero absolute/relative thresholds fail it. This does not change or conceal
  the eta result.
- Per-row scale checks cover voltage rows at 1 V and 1 kV, and KCL rows at
  1 mA and 1 A. The relative bound scales with each row's SI scale; all
  residual and bound outputs retain the row's A or V type.
- A mixed KCL/voltage case verifies that changing only the KCL absolute limit
  can pass the KCL row while leaving the voltage row and both eta values
  unchanged.
- Invalid dimensions, out-of-bounds sparse coordinates, non-finite inputs,
  negative or over-limit tolerances, overflowed products/sums/residuals, and an
  overflowed absolute-plus-relative bound are rejected explicitly.

The observed zero-source threshold is a regression fixture value based on the
existing RC bake-off result; it is not a general solver tolerance or error
bound. See the [design analysis](analysis.md) and
[MNA solver evaluation](../../mna-solver-evaluation.md).

## Validation

- `cargo test -p electrocad-circuit`: 40 passed, 0 failed.
- `cargo clippy -p electrocad-circuit --all-targets -- -D warnings`: passed.
- `cargo build -p electrocad-circuit --all-targets`: passed.
- `rustfmt --edition 2021 --check crates/circuit/src/lib.rs`: passed.
- `git diff --check`: passed.

## Scope limits

This is a diagnostic utility for explicitly classified, original MNA equations.
It does not choose a row classification for an arbitrary backend matrix, infer
physical tolerances, change solver acceptance, or establish cross-backend error
bounds. Existing sparse bake-off acceptance and its `eta = 1` zero-source
failure remain intact.
