# Full-width Results chart details — Wayland UX critic

Date: 2026-12-03

## Setup and method

The prototype ran on native Hyprland 0.57.2 Wayland (`xwayland=false`) at
scale 1 on a 3840×2160 display. The floating workbench client was exactly
1000×700 and 1256×756. The built-in one-hour demonstration completed at
3,600 s with 3,600 reports.

The initial `/org/a11y/bus/IsEnabled` value was `false`; the initial
`toolkit-accessibility` GSettings value was `true`. I temporarily enabled the
AT-SPI bus so AccessKit registered the application. I opened and closed chart
details with AT-SPI `Action.DoAction`, read paragraph text and component
extents, and sent a sequential Tab traversal through Hyprland's
`send_shortcut`. These were generated accessibility and keyboard events, not
physical keyboard input. Orca was not launched. No design values were edited
and no project was saved.

## Expanded paragraph size and visibility

AT-SPI returned the complete data-derived paragraph for each disclosure. The
width and height below are `Component.GetExtents` results in logical pixels;
the display scale was 1. Each disclosure's open action scrolled the paragraph
into view. The scroll animation needed about one second to settle. Once settled,
every character from the beginning through the paragraph's ending was visible
without a second Results scroll.

| Detail | Characters | 1000×700 paragraph | 1256×756 paragraph | Ending visible |
| --- | ---: | ---: | ---: | --- |
| Current | 510 | 602×130 px | 712×111 px | `every report remains retained for sample inspection.` |
| Terminal/load | 520 | 602×130 px | 712×111 px | `every report remains retained for sample inspection.` |
| Wire temp | 602 | 602×149 px | 712×130 px | `Conductor temperatures are post-step values at each report time.` |

The full-width detail row uses about three times an individual chart card's
width. At 1000×700, the chart row and complete detail text do not fit vertically
in the same Results scroll position; opening a disclosure brings its own full
paragraph into view. At 1256×756, Current's chart row and its entire paragraph
were both visible after focusing the chart group. Opening Terminal/load or
Wire temp brought the full respective paragraph into view.

The three chart cards stayed in their original horizontal order: Current,
Terminal/load, Wire temp. Their plots, labels, legends, time ranges, and
Show/Hide details controls stayed attached to the corresponding cards. The
controls remained visible without overlap or clipping in the chart-row views.

## Focus traversal and visual focus

From the Results tab, eight compositor-sent Tab events produced this focused
sequence in the live AT-SPI state:

1. Current chart
2. Terminal/load chart
3. Wire temp chart
4. Current details
5. Terminal/load details
6. Wire temp details
7. Previous retained sample

The chart group and its detail toggle both showed visible focus borders. The
focused Wire temp chart and its focused Hide details button are shown in the
wide-size screenshots. This validates the live AccessKit/Hyprland focus path;
it does not establish physical keyboard behavior.

## Model and energy values

The disclosure and scroll actions did not alter the simulation. Before and
after opening each detail, the run stayed at 3,600 s with 3,600 reports and
sample 3,600/3,600. The retained sample stayed at current 1.9915955 A, battery
terminal 47.840672 V, load 47.798293 V, and 25.327234 °C for each wire. The
dashboard stayed at 1.992 A, 47.841 V, 90.04% SOC, 25.33/25.33 °C, and a
−2.976×10⁻⁸ J residual. No model inputs changed; the energy ledger remained in
the Results view.

## Screenshots

- [Current details at 1000×700](30-current-details-expanded-1000x700.png)
- [Three chart cards and controls at 1000×700](32-current-chart-row-full-1000x700.png)
- [Terminal/load details at 1000×700](34-terminal-details-expanded-1000x700.png)
- [Wire temp details at 1000×700](35-wire-details-expanded-1000x700.png)
- [Current details at 1256×756](36-current-details-expanded-1256x756.png)
- [Current chart focus and chart row at 1256×756](37-current-chart-focus-1256x756.png)
- [Current detail-toggle focus at 1256×756](38-current-toggle-focus-1256x756.png)
- [Terminal/load details at 1256×756](39-terminal-details-expanded-1256x756.png)
- [Wire temp details at 1256×756](40-wire-details-expanded-1256x756.png)
- [Wire temp chart focus at 1256×756](41-wire-chart-focus-1256x756.png)
- [Wire temp detail-toggle focus at 1256×756](42-wire-toggle-focus-1256x756.png)

## Cleanup

The workbench process was stopped. AT-SPI `IsEnabled` was restored to its
initial `false`; `toolkit-accessibility` was restored to its initial `true`.
Hyprland returned to its original single tiled Ghostty client at
3796×2116. No Orca process was started, and no project was saved.
