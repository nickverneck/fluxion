# Polarization voltage cutoff event search

## Change

The enabled one-branch battery model no longer decides voltage cutoff from
only the requested-step endpoint. It scans candidate elapsed times in ascending
order from the original wire temperatures and polarization voltage. The
maximum sample gap is one sixteenth of the smallest configured characteristic
scale: minimum RC time constant across the material-valid resistance range,
conservative one-kelvin Joule-heating time for either wire, and finite wire
cooling time constant. Sampled local voltage minima receive bounded
golden-section refinement. A candidate must descend strictly from its left
sample and be no higher than its right sample; this admits the leading sample
of a flat-bottomed valley without treating a constant voltage plateau as a
minimum at every scan point. An above-to-below bracket is localized by
bisection, with every candidate re-solved from the original step state.

The scan caps candidate evaluations at 65,536. An interval that cannot meet the
sample-gap requirement, or a minimum/root refinement that runs out of budget,
returns `VoltageEventSearchUnresolved` without mutating simulation state.
The documented guarantee is limited to below-cutoff intervals wider than the
maximum sample gap. It does not certify sub-gap excursions, tangent touches,
or the ordering of multiple extrema inside one gap. The legacy branch-disabled
path is unchanged.

## Independent cutoff regression

The regression was derived independently from the documented copper AWG
geometry and temperature law, the zero-convection lumped wire equation, and
the closed-form RC response. With 48 V OCV, 5 Ω battery resistance, 0.1 Ω
load, two 2 m copper AWG40 conductors, 25 °C initial/ambient temperature, no
convection, `Rp=1 Ω`, `Cp=0.01 F`, and a 35.25 V cutoff, the reference gives:

| Candidate elapsed time | Terminal voltage |
| ---: | ---: |
| 1 ms | 35.30432670386104 V |
| 3 ms | 35.04919885249469 V |
| 100 ms | 35.50930475081042 V |

The first threshold crossing is 0.0013864196072560732 s. The source test
verifies that `step` stops at this event even though the full-step endpoint is
above the cutoff. It checks localized endpoint voltage and state, copper-valid
wire temperature, chemical/internal/polarization energy integrals, and the
energy residual. A 34.0 V no-crossing control runs the full 100 ms and emits no
event. A deliberately under-resolved 3600 s request verifies the explicit
budget error and unchanged state.

A second 3600 s regression uses `Rload=1e12 Ω`, `Rp=1e-12 Ω`, and `Cp=1e12 F`
with the standard copper AWG12 conductors. The requested interval requires
about 57,600 event samples at the one-sixteenth-second gap. The polarization
voltage is below terminal-voltage f64 resolution, so the sampled trace is
flat, remains above a 47 V cutoff, and completes without spending the budget
on repeated refinements of that plateau.

The active-branch whole-run energy regression now covers one hour using 1 s
steps on the standard copper AWG12 configuration. It closes the cumulative
energy ledger within `1e-7 J` and takes about 0.60 s in the local test run.

## Validation

Validation completed successfully:

- `cargo test --workspace --quiet`: 217 tests passed on the final snapshot.
- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support`: 399 tests passed on the final snapshot.
- Strict `cargo clippy --workspace --all-targets -- -D warnings` and the
  equivalent Workbench-manifest Clippy command passed.
- Workspace and Workbench builds passed.
- Workspace and Workbench format checks passed; `git diff --check` passed.
