# Final dashboard sample scope — native Wayland retest

## Setup and input

Fresh ElectroCAD process on native Hyprland/Wayland, scale 1, using a floating
1000×700 client and then a 1256×756 client. Synthetic pointer actions used
Hyprland's cursor move and `send_shortcut` mouse-left injection; keyboard
shortcuts entered `12` Ω and the `3` s Run Until target. No physical input was
used. The temporary project was not saved.

## Completed run with an earlier report selected

At both sizes, I applied Load resistance 12 Ω, ran through 3 s, and activated
Previous once. Results showed `Sample 2 of 3 · t = 2 s`, while the four fixed
dashboard tiles continued to show the 3 s report with explicit `FINAL` labels.
The cumulative energy residual retained its separate `RESIDUAL · NO LIMIT`
label and value.

- At 1000×700, `FINAL CURRENT`, `FINAL TERM V`, `FINAL SOC`, and
  `FINAL WIRE TEMP` fit within their cards with no clipping or overlap. See
  [sample 2 at 1000×700](sample-2-final-values-1000x700.png).
- At 1256×756, `FINAL CURRENT`, `FINAL TERMINAL`,
  `FINAL STATE OF CHARGE`, and `FINAL WIRE TEMP` fit and remain readable.
  See [sample 2 at 1256×756](sample-2-final-values-1256x756.png).

The residual remains at the run level while sample navigation changes. Run #1,
the Load selection, and the unsaved 12 Ω edit remained present through the
Results view. These screenshots reproduce the scope distinction; the current
and terminal traces are nearly flat over this short 3 s interval.

## Intermediate snapshot scope

From the completed 3 s run, Single Step extended the session to 4 s. The new
snapshot used `LATEST` labels, not `FINAL`, while preserving the separate
residual tile. This was checked at both sizes:

- [single-step snapshot at 1000×700](single-step-latest-values-1000x700.png)
- [single-step snapshot at 1256×756](single-step-latest-values-1256x756.png)

The `LATEST` labels fit without clipping at the compact size; `LATEST STATE OF
CHARGE` also fits at 1256×756.

## Accessibility and cleanup

The app process did not appear in the AT-SPI bus registry, so I could not
inspect its accessible tree or screen-reader output in this run. Physical
keyboard, pointer, and audible speech were not tested. The temporary workbench
was closed without saving, and Hyprland focus was returned to the pre-existing
Ghostty window/workspace.
