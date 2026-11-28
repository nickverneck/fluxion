# Workbench UX review round 7: numeric ticks and coincident traces

Date: 2026-11-28. Fresh hands-on X11 review of the GPUI + direct-wgpu prototype. This pass focused on the chart improvements requested by round 6 and the full results-pane scroll path.

## Scenarios exercised

- Launched the workbench at a 1000×700 client size, ran the one-hour demonstration, and confirmed it remained responsive while completing at 3,600 reports and 3,600 s.
- Read the current, terminal/load-voltage, and wire-temperature charts. At minimum width, the time axis shows its numeric endpoints without overlap; each chart shows three readable value ticks, with its SI unit in the title. The time range also remains stated in seconds.
- Compared outbound and return temperatures. Their reported values coincide; the outbound stroke is solid teal and return is dashed orange. The legend swatches use the same styles, and the visible dashes make the coincident line distinguishable without shifting sample coordinates.
- Scrolled through the entire Results content at both sizes. The full return-wire legend, aggregate energy ledger, and tolerance controls were reachable. The valid/invalid/incomplete tolerance paths had already passed round 6 and remained in the same scrollable panel.
- Resized the live window to a 1256×756 client size. All chart titles, value ranges, ticks, legends, and time ranges fit.

## Findings

No new usability defects. The minimum-height Results view requires scrolling to reach the full temperature legend and energy panel; the visible scroll cue and the Results scroll container make those controls reachable. Numeric tick values and axis units are readable at both tested sizes. Coincident wire data remains numerically unchanged and has distinct line and legend styles.

The independent code review passed, including formatter edge cases and trace-style tests. The prototype suite passed 16 tests, formatting, check, and all-target Clippy with warnings denied.

No additional follow-up tasks were needed. P1 #10 and chart tasks #22–23 are complete. Screen-reader, Wayland, high-DPI, and viewport fault-injection validation remain open under P1 #11.

## Screenshots

Temporary screenshots are in the ignored `target/workbench-ui/` directory:

- [1000×700 run and Results](../target/workbench-ui/round7-live-1000-ran.png)
- [1000×700 wire-temperature trace detail](../target/workbench-ui/round7-live-1000-temp-detail.png)
- [1000×700 fully scrolled ledger/tolerance area](../target/workbench-ui/round7-live-1000-ledger-full.png)
- [1256×756 Results](../target/workbench-ui/round7-live-1256-results.png)
- [1256×756 wire-temperature trace and legend detail](../target/workbench-ui/round7-live-1256-temp-detail.png)
- [1256×756 scrolled ledger/tolerance area](../target/workbench-ui/round7-live-1256-ledger-tolerance.png)
