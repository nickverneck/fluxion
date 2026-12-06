# Saved-project magnetic probe CLI — independent source review

## Result

No source or physics blocker found. The change reuses the existing
`electrocad-electromagnetics` sampler and CSV writer, requires caller-supplied
route directions, and labels its output as quasistatic ideal-filament samples
in vacuum. It does not add a field solver or present the samples as transient
Maxwell results.

## Review findings

- **Field inputs and project geometry:** Probe coordinates are parsed as three
  finite SI meter values through `Point3::from_meters`. Field export requires
  at least one probe and explicit `along`/`against` directions for both paths.
  It rejects geometry-free V1/V3 models and accepts routed V2/V3 projects. No
  direction is inferred from the project role or endpoint connectivity.
- **Physics and output:** Each report's discharge current is passed to the
  existing sampled polyline model with the selected path orientation; the
  existing CSV writer retains frame and observation order and records point-
  local singular errors with blank field values and a stable code. Documentation
  and CLI diagnostics disclose the ideal zero-radius vacuum path model,
  endpoint-connectivity limitation, steady-current snapshots, and the absence
  of induction/transient Maxwell effects.
- **Independent reference:** For the test geometry with parallel 2 m paths at
  `x = ±a`, `a = 0.05 m`, spanning `z = −h..h`, `h = 1 m`, and a probe at the
  origin, outbound current along `+Z` and return current against stored `+Z`
  both contribute in `+Y`. The test's sum
  `2 μ₀ I L / (4π a sqrt(a² + h²))` with `L = 2h` is dimensionally and
  directionally correct. Its relative tolerance is `1e−12`; `Bx` and `Bz`
  are constrained to that same absolute error scale. A matched-orientation
  symmetry test checks cancellation. Multiple probe ordering and routed V2
  migration also have regression coverage.
- **Output aliases and preservation:** Before simulation or opening outputs,
  the CLI checks each output against the project and the two destinations
  against each other. It resolves existing symlinks, detects same-path and
  hard-link aliases where the platform exposes file identity, and rejects
  dangling output symlinks in the `NotFound` resolution path. This prevents a
  dangling link to the other absent output from being followed later by
  `File::create`. Parse, route-validation, and simulation failure tests retain
  existing output contents.
- **Resolved regression gap:** After this review, a Unix test was added for a
  dangling magnetic-output symlink targeting the absent simulation-output
  path. It invokes `execute`, verifies the preflight rejection, and asserts the
  simulation destination remains absent and the symlink remains intact. A
  fresh test-only review confirmed the test exercises the production path; its
  exact test passed.
- **Non-blocking output limitation:** The two outputs are preflighted but not
  committed transactionally. If writing the simulation CSV succeeds and a
  subsequent field-file create/write fails for an I/O reason, the first output
  can already be replaced. The stated preservation coverage is for parse,
  validation, and simulation failures; transactional behavior across I/O
  failures would require staging both outputs before replacement.
- **Platform limitation:** The initial Windows implementation used unstable
  standard-library identity methods; a coordinator cross-target check caught
  that compile error. The fix uses target-only `same-file` 1.0.6 on Windows
  and retains std device/inode checks on Unix. A fresh portability review
  verified the dependency and Windows all-target compile; Windows runtime
  remains untested. Other targets compare canonical paths only, so distinct
  hard-link names are not detected there. See the [Windows portability
  follow-up](windows-portability-review.md).

## Validation performed

- `cargo test -p electrocad-cli --quiet` — initial review run: 17 unit tests
  and 3 integration tests passed. After adding the dangling-symlink regression,
  its exact test passed independently; the coordinator subsequently reran the
  full workspace suite, which passed with 18 CLI unit tests and 3 CLI
  integration tests (181 workspace tests total).
- `cargo clippy --workspace --all-targets -- -D warnings` — passed.
- `cargo check -p electrocad-cli --all-targets --target x86_64-pc-windows-gnu`
  — passed after replacing unstable Windows metadata calls.
- `cargo run -q -p electrocad-cli -- --help` — passed with the new options and
  model limits visible.
- `cargo clippy -p electrocad-cli --all-targets -- -D warnings` — passed.
- `cargo fmt --all -- --check` — passed.
- `git diff --check` — passed.

The implementation is otherwise scoped to the headless CLI and leaves the
simulation engine and project schema unchanged. This export is a quasistatic
analytical preview based on the existing ideal filament-path model; it is not a
conductor cross-section, material, induction, magnetic-energy, or full-field
solver.
