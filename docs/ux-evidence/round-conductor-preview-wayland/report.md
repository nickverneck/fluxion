# Round conductor preview: native Wayland UX review

## Environment and method

- Hyprland Wayland session (`WAYLAND_DISPLAY=wayland-1`), 3840×2160 display; the ElectroCAD client reported `xwayland=false` at both sizes.
- Launched the current prototype with `./prototypes/workbench-ui/run.sh`.
- Completed the built-in 48 V, one-hour run: 3,600 retained reports through 3,600 s.
- Enabled the session AT-SPI bus through `org.a11y.Status.IsEnabled`. Used AccessKit `Action.DoAction` for Run, Outbound/Return, Previous, and the Results scroll controls. Focused Return with `Component.GrabFocus`, then sent Left and Space with Hyprland `send_shortcut`.
- Captures are direct client crops at 1000×700 and 1256×756. No project file was saved or edited.

## Findings

### Pass: the panel reports the selected conductor and retained sample

At both client sizes, the radio group exposed Outbound and Return choices with a selected state and an accessible description that says the choice does not modify the design, simulation, report, or ledger. Native AccessKit activation switched each selection. At 1256×756, focusing Return and pressing Left selected Outbound and showed its focus outline; focusing Return and pressing Space selected Return. The native keyboard actions and role changes were confirmed in the AT-SPI tree.

Previous moved the selection from report 3600 to 3599 and then 3598. The preview's accessible description updated its report number/time. The displayed current was about 1.991595538 A. Both default conductors are Cu AWG 12, so changing role did not change the displayed material or numeric fields in this fixture.

### Pass: approximation, sign, and material limits are communicated

The visible and accessible caveat states that this is a uniform, infinite, solid-cylinder steady-current approximation at the 20 °C material reference. It identifies local +Z with conventional current, says electron drift is opposite, limits `Bθ` to this conductor's self-field, omits the other conductor and return path, leaves external E/Poynting unspecified, and says the preview does not feed back into simulation/project/report/ledger. It explicitly explains that negative outward-positive `Sr` means energy flows inward from the field into the conductor.

The simulation post-step wire temperature is separately labeled display-only and not used by this reference-temperature preview. The material name, profile ID, carrier assumption, uncertainty limits, and base/carrier source references appear in a named AT-SPI note and the selected-values description. The long source URLs wrap vertically without horizontal overflow in the captures.

The six values have units and are exposed as separate accessible groups: `Jz`, electron drift, `Ez`, self `Bθ`, outward-positive `Sr`, and Joule heating per length. The AT-SPI labels use the same compact precision as the visible values.

### Pass: view selection and sample navigation leave cumulative results alone

The native run ledger remained cumulative at 3,600 s while the selected sample moved to 3,598 s. Before and after role/sample actions, the accessible ledger still reported battery chemical decrease `344147.72773962107 J` and load energy `342701.5581839193 J`. The run title remained `NEW PROJECT · RUN #1`; no design edit or project save occurred. The ledger's own accessible description says retained-sample navigation does not change it.

### Follow-up: the long provenance note delays the engineering readout

At 1256×756, the selected-values card has a 670 px accessible height while the Results viewport is about 338 px tall. From the panel top, two Results-down actions brought all six metrics and the full caveat into view. At 1000×700, the Results viewport is about 284 px tall and the provenance text wraps onto more lines. From the panel top, two discrete down actions showed only the first metric row; three showed all metrics and most of the caveat; four showed the complete caveat but clipped the first metric row. Thus the available 160 px Results scroll steps did not expose all six values and the full caveat together at the minimum size in this review.

The detailed profile provenance and URLs are useful, but placing them before the metrics makes the primary field results require repeated scrolling. The compact sample/wire summary also prints round-trip `f64` values for current, radius, and temperature, which adds visual noise at 1000×700.

**Task added as P2 #53:** move the six field values and complete caveat ahead of detailed source citations; keep the profile name and concise uncertainty visible, and retain full provenance/source references in the visible scroll flow and accessibility tree. At 1000×700, provide a scroll position where all six values and the complete caveat are simultaneously visible. Use compact precision for the visible summary while keeping exact values accessible. See [backlog item 53](../../backlog.md).

### Evidence gap: physical scrolling and spoken output

The Results Up/Down controls were activated through AT-SPI and moved the Results view as expected. No physical mouse wheel or trackpad was available, so native wheel/trackpad event delivery remains unverified (see P2 #8). The AT-SPI tree was inspected directly; Orca speech and pronunciation were not tested.

## Captures

- [1000×700, report 3598 and Return selected](1000x700-context-sample-3598.png)
- [1000×700, all metrics and most of the caveat after three discrete scroll steps, report 3599](1000x700-fields-near-caveat-sample-3599.png)
- [1000×700, full caveat after four steps; first metric row is clipped](1000x700-caveat-sample-3599.png)
- [1256×756, report 3598 context and provenance](1256x756-context-sample-3598.png)
- [1256×756, all six metrics and full caveat at one scroll position](1256x756-fields-and-caveat-sample-3598.png)
