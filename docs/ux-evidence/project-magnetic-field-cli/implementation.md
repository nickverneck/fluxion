# Saved-project magnetic probe CSV export

## Scope

The `electrocad` headless CLI can export sampled magnetic-field frames from a
saved V2 or V3 project when both conductor routes are present. It reuses the
existing `electrocad-electromagnetics` discharge sampler and CSV writer; it
adds no field solver or external dependency. The simulation engine, project
format, and energy ledger are unchanged.

Users supply repeatable `--field-probe X,Y,Z` points in SI meters and explicit
`--outbound-current-direction` and `--return-current-direction` values
(`along` or `against`). Direction means conventional current relative to each
route's stored vertex order. V1 and geometry-free projects are rejected for
field export because they contain no route geometry. Probe rows preserve report
and input-probe order; a singular probe remains present with blank field
components and a stable error code.

Output identity uses the standard library on Unix and target-only
`same-file` 1.0.6 on Windows. The Windows dependency was already present in the
workspace lockfile and is dual licensed Unlicense/MIT; its packaged README
states Rust 1.34.0 MSRV. Windows all-target compilation passes, but Windows
runtime behavior has not been exercised.

## Model limits

Each discharge report current is treated as steady at that report endpoint.
The sampled geometry is an ideal zero-radius filament path in vacuum. Route
terminal connectivity is not validated. The field output does not model
conductor cross-section, material response, current redistribution, induction,
magnetic energy, radiation, or transient Maxwell fields. It is an analytical
quasistatic preview, not a full-field simulation.

Output destinations are checked against the input project and each other
before simulation output files are opened. Parse, route, and simulation
validation failures do not truncate existing files. A later filesystem error
while writing the second of two outputs can leave the first output changed;
the pair is not transactionally published. See backlog item P3 #8.

## Validation

The tests compare the CLI CSV against the independent finite-segment result for
two symmetric 2 m paths at `x = ±0.05 m`, spanning `z = −1..1 m`, sampled at
the origin. With outbound current along stored `+Z` and return current against
stored `+Z`, each contribution is in `+Y`:

```text
By = 2 μ0 I L / (4π a sqrt(a² + h²)),  L = 2h
```

The asserted tolerance is `1e-12` relative to `By`; `Bx` and `Bz` use the same
absolute error scale. Additional tests cover same-direction cancellation,
ordered multiple probes, V2/V3 routes, singular-probe CSV errors, configuration
validation, project/output aliases, hard links, and a dangling-symlink alias.

See [the source review](source-review.md), [CLI usage](../../cli.md), and the
reproducible [validation transcript](validation.txt).
