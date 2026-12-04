# Independent source review: typed MNA residual diagnostic

## Disposition

No source-level blockers found for the stated diagnostic-only scope. The
evaluator uses original caller-supplied rows and row kinds, applies separate
typed absolute bounds plus a dimensionless relative term, and reports the
standard componentwise backward error independently. It does not select
production thresholds or alter any solver acceptance path.

## Findings

- `MnaResidualRowKind` distinguishes KCL rows in amperes from ideal voltage
  constraint rows in volts. `evaluate_mna_residuals` requires one kind per RHS
  row and documents that both sparse coordinates and kinds must remain in the
  original, unpermuted order. The API intentionally does not infer row kinds
  from a backend matrix.
- `MnaResidualTolerances` has no `Default`; its constructor requires typed
  `Amps` and `Volts` absolute thresholds and a finite, nonnegative relative
  tolerance in `[0, 1]`. Negative typed thresholds are rejected. The range
  restriction is documented.
- The shared row visitor computes the signed residual as `b - A*x` and the
  componentwise scale as `|b| + Σ|A_ij*x_j|`. The opt-in diagnostic applies
  `absolute(kind) + relative*scale` per row, preserves the row's unit in the
  reported residual, scale, and bound, and separately reports row eta and its
  maximum. It does not aggregate across mixed A/V rows.
- The visitor rejects dimension mismatches, out-of-range sparse coordinates,
  non-finite matrix/RHS/solution inputs, and non-finite products, row sums,
  residuals/scales, eta, and tolerance arithmetic. An exact zero row reports
  eta 0 and passes zero bounds. A nonzero residual over a zero scale fails
  with a diagnostic error rather than passing silently.
- The existing `componentwise_backward_error` path now uses the shared
  accumulation helper without diagnostic input scans. I compared it with the
  prior implementation: multiplication and per-row accumulation retain the
  same entry order, denominator, zero-denominator rule, and infinite result on
  non-finite arithmetic. The production `MAX_COMPONENTWISE_BACKWARD_ERROR`
  check and status paths are unchanged.
- Tests cover the reported zero-source voltage residual (`eta = 1` while the
  explicitly configured fixture threshold passes), exact zero rows, typed A/V
  outputs, 1 V/1 kV and 1 mA/1 A scales, independent mixed row decisions,
  malformed dimensions/coordinates, non-finite inputs, and overflow cases.
  Existing eta tests remain in place.

## Limits

This review did not run tests or the GUI. The implementation report records 40
circuit tests, strict Clippy, build, formatting, and diff-check passes. No test
currently derives row-kind labels from production DC/transient assembly or
attaches this diagnostic to the external sparse bake-off. Those remain explicit
integration work if the diagnostic is later adopted there; they are outside the
current caller-classified utility scope.

See the [implementation report](implementation.md) and
[design analysis](analysis.md).
