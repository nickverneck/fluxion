# Battery polarization branch implementation

## Status

The headless model, strict Project V6 persistence, CLI, and Workbench summary,
ledger, accessible assumptions, and selected-sample Vp inspection are
implemented. Fresh source and numerical reviews pass, including the missed
interior-cutoff and flat-voltage plateau regressions. Native Wayland reviews
pass for visible settings, energy accounting, AT-SPI descriptions and focus
order, and selected report samples at 1000×700 and 1256×756.

## Changes

- Added the typed, optional `BatteryPolarizationConfig` (`Ohms`, `Farads`) to
  the battery design. `None` keeps the existing solver dispatch and numerical
  calculations; initial polarization voltage is zero.
- Added a separate analytical one-branch solver for positive discharge under
  flat nominal OCV. Each step freezes total loop resistance at iterated
  time-average wire temperatures and analytically calculates endpoint state
  plus `∫I dt`, `∫I² dt`, and `∫Vp² dt`. `expm1` and small-argument series
  protect the exponential moments. Non-finite or invalid derived values are
  rejected.
- Fed exact mean-square current into the existing analytic lumped-wire thermal
  step as constant average Joule power. Wire resistance is sampled at the
  analytic average wire temperature; this remains a within-step
  electrothermal approximation.
- Used integrated charge for SOC and re-solved each voltage/SOC localization
  candidate from the original step's polarization state. Endpoint voltage and
  current are instantaneous report observables; energy values are interval
  integrals.
- Added separate polarization-resistor heat and signed capacitor stored-energy
  change to the energy ledger and tolerance scale. The balance includes
  chemical input, `R0`, load, wire, and `Rp` heat plus capacitor storage change.
- Added strict Project V6. The battery requires explicit `polarization_branch`
  (`null` or finite positive `resistance_ohm`/`capacitance_f`) and model
  revision 2. V1–V5 retain their strict original DTOs and revision 1, migrate
  with polarization disabled, and save as V6.
- Added read-only Workbench rows for branch status/settings and flat-OCV,
  discharge-only limits; added separate branch terms and boundary text to the
  energy panel. CSV and CLI report parameters, endpoint/interval semantics,
  and model limitations.

## Focused validation

- `cargo test -p electrocad-simulation`: 48 tests passed. The new regressions
  compare closed-form endpoints and integrals at several durations, check
  small-step moments, exercise loaded sag and high-resistance recovery, verify
  independent one-step and whole-run energy closure, check SOC/voltage cutoff
  localization, reject invalid/non-finite derived values, preserve disabled
  branch ledger/scope behavior, and check active/disabled CSV conventions.
- `cargo test -p electrocad-project`: 35 tests passed. V1–V5 migrations all
  leave the branch disabled; V6 active round-trip, explicit null, missing-field,
  unknown-field, and invalid-value checks pass.
- `cargo test -p electrocad-cli`: 32 tests passed, including the process-level
  integration tests and active V6 branch reporting/CSV export.
- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support`: 399 tests
  passed. Read-only settings/limits and both energy-boundary descriptions have
  focused coverage.
- `cargo test --workspace`: all 217 workspace unit/integration tests passed
  (including the package counts above and the circuit/electromagnetics/geometry
  suites).
- `cargo fmt --all -- --check` and the equivalent Workbench-manifest format
  check passed. `git diff --check` passed.
- Strict Clippy passed for both `cargo clippy --workspace --all-targets --
  -D warnings` and the Workbench manifest with `--all-targets -- -D warnings`.
- Both `cargo build --workspace` and the Workbench-manifest build passed.

## Model limits

This is one user-supplied discharge-only RC branch with flat OCV. It does not
support charging/current reversal, SOC-dependent OCV, battery thermal state,
multiple branches, manufacturer fitting, electrochemical state, or aging. The
high-resistance relaxation regression checks the analytical near-open-circuit
limit; the UI does not yet model or record switch/load-change events. The exact
RC response applies only to the frozen sampled resistance. It does not provide
exact spatial wire heating or fully coupled within-step electrothermal
behavior.

The model remains a user-supplied discharge-only RC branch with flat OCV. The
one-sixteenth characteristic-scale event scan has a 65,536-candidate budget;
it cannot guarantee detection of excursions narrower than a sample gap,
tangent touches, or globally earliest ordering among unresolved extrema.
Native Wayland testing was at scale 1 on Hyprland, and did not test Orca speech.
Completed follow-up evidence: [Battery accessibility implementation and reviews](accessibility-fix-implementation.md), [sample-voltage implementation and reviews](sample-voltage-implementation.md), and linked native Wayland reports. These UI changes remain read-only and do not add a physical effect.
