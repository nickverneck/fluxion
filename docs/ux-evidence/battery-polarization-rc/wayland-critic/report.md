# Fresh native Wayland UI/UX review: battery polarization branch

## Scope and setup

Reviewed the current Workbench build on Hyprland/Wayland at scale 1. The native
client was confirmed as `xwayland=false` at exactly 1000×700 and 1256×756.
The monitor stayed at 3840×2160. I rebuilt with Rust 1.97.1 into the
Workbench wrapper's `target/workbench-ui` directory before launching it.

Opened a disposable Project V6 with the branch enabled (`Rp = 0.2 Ω`,
`Cp = 30 F`) through Workbench's Open dialog. I took one single step to
`t = 1 s` to expose the Results ledger; I did not run the one-hour preset.
The project was not edited or saved.

## Findings

### P1 — Active branch settings and model limits are missing from AT-SPI

At both window sizes, the Battery Properties inspector visibly presents
`Polarization RC`, the active Rp/Cp values, and `Flat OCV · discharge-only ·
one optional RC branch`. The AT-SPI tree exposes only `Properties for Battery`
for that inspector section. It contains no accessible names, descriptions, or
static-text nodes for `Polarization RC`, the Rp/Cp values, or `Battery model
limits`. This leaves the active branch and its assumptions unavailable to
screen-reader users even though they are visible on screen.

**Suggested follow-up:** expose the branch state, values, units, and model
limits as accessible static text or a described group. Keep read-only text out
of sequential Tab order. Verify enabled and disabled projects at both window
sizes.

### P2 — The branch voltage state is not inspectable in Results

After the first step, Results exposes current, terminal/load voltage, and wire
temperature plots and sample details, but no polarization-voltage (`Vp`)
series or selected-sample value. The loaded project state also shows only that
the next run starts at `t = 0 s`; it does not display `Vp(0)`. The Workbench
view therefore does not let a user inspect the branch state at startup or its
endpoint response.

**Suggested follow-up:** show the active branch's initial `Vp = 0 V` and its
endpoint `Vp` in exact sample details, or add a labeled time series. Preserve
the existing distinction between endpoint observables and interval energy
totals.

## Checks that passed

- The Rp/Cp values and flat-OCV/discharge-only limit text are readable at
  1000×700 and 1256×756. The settings remain read-only in Workbench; no Rp/Cp
  editing controls are presented.
- No fixed overlap was visible. At 1000×700 the inspector summary fits above
  the footer. At 1256×756 the branch settings wrap onto multiple lines but
  remain legible. Results uses its explicit scroll controls; the complete
  ledger entries can be brought into view at both sizes.
- The Results ledger separately names battery internal-resistance heat,
  polarization-resistor heat, and signed polarization-capacitor stored-energy
  change. Their accessible descriptions explain the boundary and sign. The
  one-step display showed `0.31662274818912656 J`, `0.006482255808283658 J`,
  and `+0.05596392204943027 J`, respectively; residual was
  `-2.86989399259085509e-14 J`.
- The ledger names joules and provides readable descriptions for battery
  chemical decrease, load energy, aggregate wire stored heat, net signed
  wire-to-ambient convection, and numerical residual. Switching the energy
  display J → Wh → J changed only the display values: the Results sample stayed
  at `t = 1 s`, the run remained `#1`, and returning to joules restored the
  original values. The loaded project SHA-256 was identical before and after
  this read-only UI action (`274c585594757550b895451e796eee6dcb00e502bde3c90d8310705963617c42`).
- The model-limit copy makes no claim of charging or electrochemical behavior.
  It states flat OCV, discharge-only operation, and one optional RC branch.

## Evidence

- [Battery Properties after open, 1000×700](active-v6-loaded-1000x700.png)
- [Results and Battery Properties after one step, 1000×700](active-v6-after-one-step-1000x700.png)
- [R0 heat, Rp heat, and capacitor storage rows, 1000×700](active-v6-energy-rows-correct-1000x700.png)
- [Results and Battery Properties, 1256×756](active-v6-middle-1256x756.png)
- [R0/Rp heat and capacitor storage rows, 1256×756](active-v6-energy-up-2-1256x756.png)
- [AT-SPI Results tree at 1000×700](active-v6-after-one-step-1000x700.json)
- [AT-SPI Results tree at 1256×756](active-v6-energy-up-2-1256x756.json)
- [Disposable active-branch Project V6](active-project-v6.json)
- Project hash comparison: [before](project-sha256-before.txt),
  [after](project-sha256-after.txt).

This was a live presentation and accessibility-tree review, not an independent
physics-validation run. I did not test audible Orca speech.

## Cleanup

Closed the Workbench instance and its Open dialog. Restored AT-SPI
`IsEnabled=false`, matching the recorded initial state. The active workspace
returned to the original Ghostty window; its client geometry and the monitor
mode/scale match the before snapshots. Removed the disposable `/tmp` project
and CSV. Before/after window, workspace, monitor, and accessibility state are
recorded alongside this report.
