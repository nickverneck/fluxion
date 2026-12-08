# Workbench sample inspector current density

## UI behavior

The selected-sample inspector now reads the two endpoint cross-section-average current-density magnitudes directly from the selected retained `StepReport`. The visible row shows compact values in `A/m²` for the outbound and return conductors. The existing exact-values disclosure and its accessible summary include the shortest round-trip `f64` values for both conductors.

The row labels these values as a lumped endpoint average and says they are not the local cylinder `Jz` shown in the separate analytical preview. Previous/Next sample navigation continues to select a single retained report; this display does not recalculate the simulation or change interval energy totals, cumulative ledger values, project state, or solver output.

## Validation

- `selected_sample_current_density_shows_zero_and_selected_exact_values` checks zero values, distinct outbound/return values, selection of the second retained report, compact display precision, exact values, and the local-versus-lumped explanation.
- The TestPlatform disclosure/layout check verifies a painted sample-density row and, when TestPlatform provides an accessibility tree, its visible label at 1000×700 and 1256×756. Opening the existing sample disclosure continues to expose the complete exact report summary at both sizes.
- Prototype tests with `gpui-test-support`: 441 passed.
- Prototype build passed. Strict Clippy passed with `gpui-test-support` and all targets; formatting and `git diff --check` passed.

## Limits

These are per-sample scalar magnitudes derived by the simulation engine. This UI change adds no density chart, direction, or spatial field visualization. The local infinite-cylinder analytical preview remains a separate model with its own assumptions.
