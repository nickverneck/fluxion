# Workbench UX review round 6: plots and energy tolerance

Date: 2026-11-28. Hands-on X11/i3 review of the GPUI + direct-wgpu prototype on a 3840×2160 desktop, launched with `./prototypes/workbench-ui/run.sh` using Rust 1.97.1. This review focused on the Results plots, energy boundary, explicit tolerance workflow, scrolling, and keyboard access.

## Scenarios exercised

- Resized the client to 1000×700, clicked **Run 1 hour**, and watched the asynchronous run finish. The app stayed responsive, opened Results automatically, and showed `Complete · 3600 s`, 3,600 reports, and a 1–3,600 s sample range.
- Inspected current, terminal/load voltage, and outbound/return wire temperature plots. Their displayed ranges were `1.8920–2.0912 A`, `47.7962–47.8428 V`, and `24.9856–25.3435 °C`, with the sampled time range `1–3600 s`. At the minimum size, all three cards were visible; lower labels and the ledger required scrolling. The visible `scroll for ledger/tolerance` cue made the continuation discoverable.
- Scrolled to the ledger and verified the battery chemical decrease (`3.441477e5 J`), internal-resistance heat (`1.142339e3 J`), load energy (`3.427016e5 J`), aggregate wire stored heat (`1.482723e1 J`), signed net wire-to-ambient convection (`2.890038e2 J`), and residual (`-2.976060e-8 J`). The two wire energy terms are explicitly aggregate. The convection description explains that negative energy means heat enters from ambient.
- Left both tolerance fields blank and applied no limit: the UI said `NO LIMIT`, showed the raw residual, and stated that no pass/fail limit was applied.
- Entered absolute tolerance `0.1 J` and relative fraction `0.01`. The UI displayed scale `6.882955e5 J`, allowed bound `6.883055e3 J`, residual `-2.976060e-8 J`, and `WITHIN TOLERANCE`.
- Replaced the relative fraction with `-1`, then with a blank value. Both cases showed an orange validation error and `NO LIMIT`; neither retained or displayed the previous passing assessment.
- Focused the absolute field and pressed Tab. Focus moved to the relative field with a visible outline, then to **Apply & assess**. Pressing Enter activated the focused control.
- Resized the same window to an actual 1256×756 client size. Every plot card, title, Y range, legend, and time range fit. Scrolling still exposed the full ledger and tolerance panel. Switching to Viewport and back to Results retained the run and tolerance state.

## Findings

### P1: Add numeric axis ticks or point inspection

The plots show units, a numeric Y range, and `Time: 1–3600 s`, but the grid lines have no numeric tick labels. There is no cursor readout or selected-sample value, so a user cannot determine the plotted voltage, current, or temperature at a particular time from the chart. Add readable numeric ticks or a hover/keyboard sample inspector that reports the actual time and sampled SI value. Keep the displayed values tied to the retained `StepReport` series.

### P1: Make coincident wire-temperature traces identifiable

The demo uses identical outbound and return conductors with the same initial temperature and ambient, so their temperature series coincide. The legend names both wires and uses separate teal/orange swatches, but on the chart the orange curve covers the teal one and appears as a single line. Show coincident series clearly, for example with contrasting line patterns/markers or a sample readout that lists each wire separately. Do not offset or otherwise alter the physical data to make the lines appear different.

### Passed with a known limitation: scrolling and tolerance status

The minimum-height layout requires scrolling below the plots to reach the ledger and tolerance inputs, but the cue is visible, the results pane scrolls, and the fixed run/status bar remains visible. Blank, valid, invalid, and incomplete tolerance states behaved correctly, and the valid assessment was visible both in the panel and fixed status area. No additional layout task is needed from this review.

Keyboard focus was visibly outlined for tolerance fields and the action button. A native screen-reader was not available for this pass; accessible-name announcement remains part of the open P1 #11 work.

## Follow-up tasks

- P1 #22: add numeric plot ticks or point inspection with time/value units.
- P1 #23: visibly identify coincident outbound and return temperature traces without changing their values.

P1 #10 remains open until these chart-readability tasks are addressed. The code review passed separately; this is the requested task-based UX review.

## Screenshots

Screenshots are temporary evidence under the ignored `target/workbench-ui/` directory:

- [1000×700 Results after the run](../target/workbench-ui/ux-r6-minimum-results-top.png)
- [1000×700 scrolled to ledger and tolerance fields](../target/workbench-ui/ux-r6-no-limit-controls.png)
- [1000×700 valid tolerance assessment](../target/workbench-ui/ux-r6-valid-tolerance.png)
- [1000×700 invalid tolerance](../target/workbench-ui/ux-r6-invalid-tolerance.png)
- [1000×700 incomplete tolerance pair](../target/workbench-ui/ux-r6-incomplete-tolerance.png)
- [Visible keyboard focus on relative tolerance](../target/workbench-ui/ux-r6-keyboard-relative.png)
- [1256×756 Results with all plot labels visible](../target/workbench-ui/ux-r6-1256-results-top.png)
- [1256×756 ledger and tolerance controls](../target/workbench-ui/ux-r6-1256-tolerance.png)
- [1256×756 valid assessment](../target/workbench-ui/ux-r6-1256-valid.png)
