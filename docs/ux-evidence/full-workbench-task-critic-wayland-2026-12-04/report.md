# Full workbench task critique — native Wayland

**Date:** 2026-12-04
**Platform:** Hyprland 0.57.2, native Wayland, 3840×2160 at scale 1
**Test window:** PID 279467, workspace 4; 1000×700 and 1256×756
**Result:** Core task passed. One accessibility failure and one responsive-layout issue need follow-up.

## Workflow and outcome

I launched a separate workbench process and used it for the complete workflow. The existing unsaved PID 259162 was not interacted with, resized, or closed. The test app remained marked **UNSAVED CHANGES**; I did not save the project.

At 1000×700, I selected Load, changed resistance from 24 Ω to 12 Ω, applied it, set the absolute target to 3 s, and activated **Run Until**. The run completed at **3.000 s** as Run #1 with three retained reports. The UI switched to Results immediately after the click; my first capture script tried to read the target field after that transition and stopped. A fresh AT-SPI snapshot then confirmed completion and the full workflow continued. This was a capture-timing issue; the run and its result were present.

The accessible chart summaries reported:

- Current: 3 reports over 1–3 s; displayed Y range 3.77–4.16 A.
- Terminal/load: 3 reports over 1–3 s; displayed Y range 47.59–47.69 V.
- Wire temperature: outbound and return copper AWG12; 3 reports over 1–3 s; displayed Y range 25.007–25.023 °C.

I moved from sample 3 to sample 2 and back. The sample-2 accessible summary gave current 3.9665313224554444 A, battery terminal voltage 47.68267749420357 V, load voltage 47.59837586946533 V, and both end-of-step wire temperatures 25.01467569447374 °C. The run-level ledger remained at the final 3 s endpoint while the sample inspector moved, consistent with its “Final energy ledger” label.

The visible final ledger showed battery chemical decrease **5.711805e2 J**, battery internal-resistance heat **3.776009e0 J**, load energy **5.664013e2 J**, aggregate wire stored heat **9.946382e−1 J**, net wire-to-ambient convection **8.516898e−3 J**, and residual **−7.927686e−15 J**. The UI clearly showed **NO LIMIT** and “no pass/fail limit applied”; it did not present the residual as a tolerance pass.

Switching back to Viewport preserved Run #1 and the completed status. Load remained selected in the hierarchy, the inspector still showed 12 Ω, and the physical preview remained labeled “not to scale” and “no field data.”

## Findings

### Pass — task flow, chart labels, and selection preservation

The Load edit and short transient run were straightforward. At both client sizes, chart titles, units, sample count, time span, and displayed ranges were visible and available in AT-SPI names. Sample navigation and exact sample values were available as named controls and text. Results-to-Viewport navigation retained the Load selection, resistance value, and completed result.

Keyboard focus was visible in the Results view: Tab from the Results control focused the Current chart and drew a cyan outline around the chart card. The injected Previous-sample activation also left a visible outline on the focused sample control. Evidence: [focused chart at 1000×700](live/results-first-tab-focus-1000x700.png), [sample 2 with exact values](live/sample-previous-exact-1000x700.png), and [returned Viewport at 1256×756](live/returned-viewport-1256x756.png).

### Fail — detailed energy ledger is missing from the accessibility tree

The ledger and residual are legible visually, and the tolerance inputs and assessment button have accessible names. However, the ledger row labels, values, units, and residual explanation did not appear as AT-SPI nodes or text. The full Results tree contained no named ledger rows, and an `Atspi.Text` probe returned no ledger text. A screen-reader user therefore cannot traverse the values that are central to the energy-accounting workflow.

Evidence: visual ledger across [first rows](live/ledger-up-2-1256x756.png), [remaining rows and residual](live/ledger-up-1-1256x756.png), and [bottom/tolerance state](live/ledger-bottom-1256x756.png); [AT-SPI text-interface probe](live/atspi-text-interface-probe.json) and [full tree snapshot](live/results-ledger-full-1256x756.json).

### Partial — sample inspector is below the plot-header viewport

At the Results plot-header position, the chart cards fit and remain readable. The sample card falls below the visible central area at 1000×700 and is partly below it at 1256×756; it becomes visible after scrolling Results to the middle. The header does identify Home/End behavior and the Results scroll buttons are present, so this is a discoverability and layout limitation rather than lost sample data. AT-SPI continued to report the offscreen sample controls as showing, which did not indicate their actual visible placement.

Evidence: [plot header at 1000×700](live/results-first-tab-focus-1000x700.png), [plot header at 1256×756](live/results-header-1256x756.png), and [sample card after navigation](live/sample-previous-1000x700.png).

## Prioritized follow-up tasks for the backlog

1. **P1 — Expose energy ledger rows semantically.** Add accessible rows for every ledger term with its label, exact value, SI unit, boundary direction/sign convention, and an accessible residual explanation. Expose tolerance status as “no limit applied” until both limits are set. Validate the complete tree at both target sizes.
2. **P2 — Keep retained-sample navigation discoverable at compact sizes.** At 1000×700 and 1256×756, keep the selected sample/time and Previous/Next controls visible near the plot header, or make keyboard focus reliably scroll the inspector into view. Preserve the current chart/ledger scrolling behavior and distinguish the selected sample time from the final run-ledger time.

## Evidence and limitations

The [`live/`](live/) directory contains screenshots, focused accessibility snapshots, injected-input logs, and repeatable driver scripts. Input was synthetic: keyboard shortcuts and pointer clicks were injected through Hyprland; component/sample actions used AT-SPI. No physical mouse/keyboard input was used. AT-SPI logged AccessKit adapter signature warnings during traversal, but the tree names, states, values, and screenshots used above were captured. This was a UI workflow review, not an independent numerical validation of the physical model.

## Cleanup and preserved window

Only critic-owned PID 279467 was terminated. Workspace 2 is active; AT-SPI `IsEnabled=false`, toolkit accessibility `true`, and screen-reader `false`. The original PID 259162 remains alive on workspace 3 at `(100,100)`, size `1256×756`, native Wayland. Its identity and geometry matched the read-only pre-cleanup record. See [pre-cleanup state](live/pre-cleanup-state.json) and [cleanup state](live/cleanup-state.json).
