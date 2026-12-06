# Battery polarization inspector accessibility source review

**Result:** No source blocker found. This review confirms the UI-side accessibility contract; native AT-SPI behavior and live focus order still require the paired Wayland review.

## Findings

- The Battery inspector converts only the `Polarization RC` and `Battery model limits` summary rows into AccessKit `Group` nodes. Each has a stable accessible label and a description. The generic row helper adds no `tab_index`, focus tracking, or action, so these read-only groups are not sequential Tab stops.
- Active-branch description reads the configured typed `Ohms` and `Farads` values using the retained f64 formatter, names `Rp`/`Cp` and their units, states `Vp(0) = 0 volts`, and identifies flat nominal OCV, discharge-only behavior, and one optional branch. Disabled wording explicitly says no branch is included and explains the zero initial condition if enabled.
- The separate limits description also states that charging/current reversal, SOC-dependent OCV, and electrochemical cell behavior are unsupported. Visible row content and layout are unchanged; the accessible description does not imply additional physics.
- Rendering the inspector derives descriptions from the current `SimulationModel` configuration. It does not update the model, project, run results, or energy ledger.
- The new feature-enabled TestPlatform regression constructs active and disabled models at 1000×700 and 1256×756 and checks exact copy. Its optional AccessKit-tree branch checks named Group role and nonfocusability, but the local TestPlatform reports no tree, so that branch did not exercise live node structure in this environment. Native AT-SPI inspection remains necessary.

No production or test changes were made during this review.
