# Final dashboard sample scope — initial UX review

## Setup and workflow

Fresh ElectroCAD workbench process on native Hyprland/Wayland at a 1000×700
client size and scale 1. The critic changed Load resistance from 24 Ω to 12 Ω,
ran until 3 s, inspected current/voltage/wire-temperature charts and exact
sample data, navigated down to the energy ledger and tolerance controls, then
returned to the Viewport. Run #1, Load selection, and the edited resistance
persisted. Results scrolling controls and End navigation reached the bottom
section.

## Finding — P2: make the bottom dashboard's time scope explicit

After selecting `Sample 2 of 3 · t = 2 s`, the fixed bottom strip still showed
the end-of-run values from 3 s: current 3.967 A, terminal voltage 47.683 V,
SOC 99.98%, and wire temperatures 25.02/25.02 °C. The strip has no `Final
sample` or end-time qualifier, so it can be read as values for the selected
2 s sample. The energy residual is already identified as a run-level value.

![Sample 2 selected while the bottom dashboard remains at final-run values](sample-2-dashboard-still-final.png)

### Follow-up task

Label the fixed Current, Terminal, SOC, and Wire Temp values as the final
sample, or make them follow the selected retained sample. Keep the cumulative
run ledger and run-level energy residual clearly distinct. Validate with a
longer run where selected and final sample values visibly differ, and check the
compact native Wayland layout plus accessible names.

## Unverified

The launched process did not appear in AT-SPI enumeration although the bus and
registry were active, so no screen-reader result is claimed. Physical pointer,
physical keyboard, and audible speech were not tested. The test process was
closed without saving the user's project.
