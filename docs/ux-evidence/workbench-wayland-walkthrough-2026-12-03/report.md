# Workbench live Wayland UX review — 2026-12-03

## Scope and setup

I launched the current prototype with `./prototypes/workbench-ui/run.sh` in the active Hyprland session. The workbench window was native Wayland (`xwayland=false`) on HDMI-A-1 at 3840×2160, scale 1, 30 Hz. I resized the window to 1000×700 and 1256×756 and captured the actual rendered client area at each size.

The walkthrough covered the default battery/wire/load design, one fixed simulation step, a one-hour run, the Results plots and energy ledger, and saving the project. To drive the real app from this session, I enabled the existing AT-SPI bus and invoked buttons through AccessKit's exported `org.a11y.atspi.Action.DoAction`. These were live application actions, not GPUI test-support events. I did not use physical mouse/keyboard input. Orca is not installed, so this is not a spoken screen-reader review.

## Walkthrough results

- `Single Step` completed at 1.000 s. The status cards showed 1.992 A, 47.841 V terminal, 100% SOC, 25.00 °C on both wires, and a `6.041e-14 J` residual.
- `Run 1 hour` completed at 3600.000 s with 3,600 reports in about two seconds of wall time. The final values were 1.992 A, 47.841 V, 90.04% SOC, 25.33 °C on both wires, and a −2.976e-8 J residual.
- `Save project` wrote the default `electrocad.json` and showed `Saved` feedback. That file did not exist before the review; I removed the generated file after verifying the save flow.
- At both sizes, the three plots, the simulation controls, status, and summary cards stayed in the client. At 1256×756, the hierarchy's lower rows and the ledger's lower rows require scrolling; the visible bounded scroll controls and `Results · Home: plots · End: ledger + tolerance` cue make those paths discoverable. Scrolling to the bottom exposed the numerical residual and the blank-by-default tolerance form, with `NO LIMIT` and `choose and apply both tolerances` visible.
- The persistent model/fidelity notice, simulation boundary description, plot units/legends, and energy residual were readable in the captured views. The plot displays the actual min/max envelope and sample-time range.

## AT-SPI findings

The app registered as an AccessKit application once AT-SPI was enabled. Its action buttons exposed names and descriptions, and `DoAction` successfully drove Single Step, Run 1 hour, Results scrolling, and Save.

The `Project name`, absolute simulation-time target, and absolute/relative residual-tolerance entry nodes exposed only `Accessible`, `Action`, and `Component` interfaces. Their accessible names/descriptions provided labels and help text, but the AT-SPI objects exposed no `Text`, `EditableText`, or `Value` interface and no queryable current field contents. The visible Results plots, axes, legends, series, and sample values also had no corresponding accessible nodes in the Results subtree. The tree did include the Results scroll position, scroll buttons, tolerance inputs, and Apply action. This identifies concrete AT-SPI coverage gaps; actual speech and Orca editing behavior remain unverified.

## Follow-up tasks

1. Validate text-input value and editing exposure with Orca for project, simulation, design, and tolerance fields. If the AT-SPI tree still exposes only labels/actions, add a usable accessible current-value/edit path and verify it on Wayland.
2. Add an accessible Results alternative that conveys each plotted series, units, time range, axis range, and inspectable sample values. Verify keyboard and screen-reader access at both supported compact sizes.

## Evidence

- [One-hour Results at 1000×700](one-hour-results-1000x700.png)
- [One-hour Results at 1256×756](results-1256x756.png)
- [Ledger and tolerance at the bottom of Results](ledger-tolerance-1256x756.png)

AT-SPI was `IsEnabled=false` before the inspection and has been restored to `false` afterward. No project changes remain from the temporary save.
