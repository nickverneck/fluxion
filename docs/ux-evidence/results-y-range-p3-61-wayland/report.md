# P3 #61: native Results chart accessibility review

## Outcome

The corrected Y-axis padding rule is present in the native Wayland AT-SPI description for all four chart groups and remains present when the current-density group receives keyboard focus. At 1000×700 and 1256×756, the focused chart keeps its existing accessible name and series semantics, then appends a unit-aware sentence explaining the Y-axis padding. The expanded current-density details paragraph also contains the corrected rule. The visible Y* caption is fully visible above the chart row in both sizes.

The production application completed the one-hour demonstration run and retained 3,600 reports. Tab/Shift+Tab reached the chart groups and disclosure controls at both sizes; opening the density details and navigating back to the exact-sample control worked. Focus navigation preserved project title, run status, retained report count, selected sample during each traversal, and all eight ledger values. The [state comparison for 1000×700](state-invariance-1000x700.json) and [1256×756](state-invariance-1256x756.json) records exact values.

## Accessibility findings

The focused current-density chart is exported as an AT-SPI `panel` with its original accessible name. Its description retains the existing explanation that the series are endpoint `|I|` divided by nominal bare AWG area, are lumped averages without direction or spatial distribution, and differ from local cylinder `Jz`. It then states: “Y-axis padding uses 5% of data span; near-constant data uses 5% of the largest of 1 A/m² and the absolute values of the data minimum and maximum.” The near-constant rule therefore clearly applies 5% after choosing the magnitude scale; it does not imply a 1-unit minimum pad. The other three chart descriptions use A, V, and °C respectively. See the combined [AT-SPI description record](accessibility-review.json), the focused [compact tree](group-tab-4-1000x700.json), and [wide tree](group-tab-4-1256x756.json).

At both sizes, opening the existing density-details disclosure preserves its “Hide exact data details” accessible button name and exports the full plot paragraph with the corrected 5% rule, exact axis range, sample scope, and series semantics. The visible caption is still not a separate named AT-SPI node; its rule is now available directly in every focused chart-group description. The compact and wide screenshots show the fully visible caption and the focused current-density chart: [1000×700](group-tab-4-1000x700.png) and [1256×756](group-tab-4-1256x756.png).

Orca is not installed in this environment, so spoken focus output could not be checked. This review verifies the exported AT-SPI accessible names, descriptions, focused state, and disclosure paragraph; it does not claim that a screen reader spoke them.

## Layout and state

At 1000×700 the focused density chart bounds were `[176,197,602,246]`; at 1256×756 they were `[244,197,712,312]`. The focus outline and chart content remained visible at both sizes. The top-of-results captures show the complete caption before the chart row: [compact](results-top-1000x700.png) and [wide](results-top-1256x756.png). The wide completed-run capture shows the 3,600-report state and chart row: [hour run](hour-run-complete-1256x756.png).

Each focus comparison intentionally moved the selected report one sample backward before taking its baseline: sample 3599 at wide size and sample 3598 at compact size. During the subsequent keyboard focus and disclosure traversal, the sample stayed fixed. All eight cumulative ledger entries, including the numerical residual, matched exactly before and after both traversals. The density details and sample navigation did not change the accumulated ledger.

No new actionable layout or accessibility issue was found. The checks used native Hyprland Wayland with compositor-injected keyboard events and AT-SPI actions; they did not use a physical keyboard.

## Build and environment

- Source SHA-256: `794743f6dee3b829bda969d50a97e14c217a03c9f55f73605db987d04a76b234`.
- Production binary SHA-256: `832aedf787392ff0e3112266e6a87981582b7f45721f4eb88c360d396a9879d1`.
- Hyprland 0.57.2, `WAYLAND_DISPLAY=wayland-1`, scale 1, native Wayland client (`xwayland=false`).
- Test client PID 984638 was closed with SIGTERM without saving. Its process exited with status 143. The monitor, active workspace, original clients, cursor, toolkit accessibility preference, screen-reader preference, and AT-SPI enabled state were restored; see [restoration check](restoration-check.json).
- The Chrome title changed during the review as its live market quote updated. Its PID, class, workspace, and size were unchanged.

The SHA-256 manifest covers the report, screenshots, AT-SPI snapshots, state comparisons, logs, process provenance, and restoration evidence.
