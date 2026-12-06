# Battery polarization sample inspection implementation

## Change

- The visible Battery inspector summary now states `Vp(0) = 0 V` when the
  optional branch is active. The accessible description retains the same
  initial-state text and active/disabled model limits.
- Results sample details show `Polarization voltage Vp: … V (endpoint)` from
  the selected retained `StepReport`. A disabled branch is explicitly shown
  as `Polarization voltage: disabled (no branch)`; incomplete branch metadata
  is reported as unavailable rather than inferred.
- Exact sample disclosure includes the report position/time, full-precision
  endpoint Vp, conductor temperatures, and a statement that interval energy
  totals are separate. The energy ledger and simulation/project state are not
  changed by sample navigation.

## Validation

- Added a focused selected-report test for endpoint values, exact and compact
  precision, sample time/position, and disabled-branch copy.
- Extended the pinned sample-navigation TestPlatform scenario to use three
  actual active-branch simulation reports at 1000×700 and 1256×756. Selecting
  another report updates the Vp value/time while preserving model inputs,
  project dirty state, run identity, cumulative result time, and energy ledger.
- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support`:
  399 tests passed.
- Strict `cargo clippy --manifest-path prototypes/workbench-ui/Cargo.toml
  --features gpui-test-support --all-targets -- -D warnings` passed.
- `cargo build --manifest-path prototypes/workbench-ui/Cargo.toml` passed.
- Workbench formatting check and `git diff --check` passed.

## Reviews

Fresh source review passed. Native Wayland verified active and disabled
projects, one-hour report navigation, exact and compact endpoint values, and
project/run/ledger invariance at 1000×700 and 1256×756. The sample card is
reachable through Results scrolling and remained readable at both sizes. See
[source review](sample-voltage-source-review.md) and
[native review](sample-voltage-wayland/report.md).
