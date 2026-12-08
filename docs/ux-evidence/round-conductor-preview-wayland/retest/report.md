# Round conductor preview: P2 #53 Wayland retest

## Environment and method

- Native Hyprland 0.57.2 Wayland session on a 3840×2160 scale-1 display. The ElectroCAD window reported `xwayland=false` at both client sizes.
- Launched the current prototype with `./prototypes/workbench-ui/run.sh`; enabled the session AT-SPI bus for this review.
- Completed the built-in one-hour 48 V discharge run at 3,600 s with 3,600 retained reports.
- Used AccessKit/AT-SPI actions for the Results view, conductor choice, sample navigation, and Results scroll controls. Used Hyprland-generated Left/Space events after `Component.GrabFocus`. These are synthetic interactions, not physical mouse/keyboard input.
- Cropped captures to the 1000×700 and 1256×756 client windows. No design values were edited and no project file was saved.

## Findings

### Pass: metrics and full caveat fit together at both sizes

At 1000×700, after revealing the round-conductor panel and one additional Results-down step, all six metrics and the complete approximation caveat were simultaneously visible. The caveat includes the fixed 20 °C reference, local +Z/conventional-current convention, opposite electron drift, self-field scope, omitted return path, unspecified external E/Poynting flux, negative outward-positive `Sr` meaning inward field-to-conductor energy flow, and no feedback into project, simulation, report, or ledger.

At 1256×756, revealing the panel and using two Results-down steps exposed the same complete readout. The visible report/current/radius/temperature summary uses compact values and remains understandable. Both captures show the fixed 20 °C EM reference separately from post-step wire temperature.

### Pass: full provenance remains visible and accessible

The detailed source note follows the field readout and caveat in the Results scroll flow. Continued scrolling exposed the profile name, profile provenance, uncertainty notes, and full NBS/NIST references. The long URLs wrapped vertically in both sizes without horizontal overflow. The AT-SPI note description contains the EM profile ID, base profile ID, both uncertainty notes, and all base-property/carrier-density citations; [AT-SPI observations](atspi-observations.txt) preserves the live description and exact values.

The selected-values accessible description retains exact SI time, current, radius, temperature, and all six metric values, while the visible summary uses compact precision. The active sample was report 3599 of 3600 at 3599 s; current magnitude was 1.9915955384195454 A.

### Pass: role and sample changes preserve cumulative state

The Outbound/Return radio choices remained exposed with selected state and a no-mutation description. With Return focused, Left selected Outbound. Focusing Return and pressing Space selected Return. Previous changed the selected retained report from 3600 to 3599 and refreshed the selected-values accessible description.

Before and after sample navigation, all eight accessible ledger entries were identical. For example, battery chemical decrease stayed `344147.72773962107 J`, load energy stayed `342701.5581839193 J`, and the cumulative ledger time stayed 3600 s while the selected report was 3599 s. The visible title remained `NEW PROJECT · RUN #1`; no project file was written.

## Evidence

- [1000×700 readout fit, report 3599](1000x700-readout-fit-3599.png)
- [1000×700 provenance and wrapped citations](1000x700-provenance-citations.png)
- [1256×756 readout fit, report 3599](1256x756-readout-fit-3599.png)
- [1256×756 provenance and wrapped citations](1256x756-provenance-citations.png)
- [Live AT-SPI descriptions, exact values, and ledger entries](atspi-observations.txt)

## Remaining evidence limits

Results scroll controls were activated through AT-SPI. Physical mouse-wheel/trackpad delivery remains unverified, as does Orca spoken output. This retest does not claim either.
