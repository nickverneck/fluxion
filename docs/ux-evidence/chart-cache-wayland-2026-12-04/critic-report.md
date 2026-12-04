# Chart cache and native Wayland UX critique

**Review date:** 2026-12-04

**Environment:** Hyprland / native Wayland, workspace 3, 1256×756 and 1000×700 floating workbench window. The running process was PID 259162 and its executable was the rebuilt `prototypes/workbench-ui/target/debug/electrocad-workbench-prototype` (mtime 2026-12-04 02:31:16 -0500). Workspaces 1–2 and their windows were left untouched. The project was never saved; screenshots show `UNSAVED CHANGES`.

## Disposition

- **P2 #22 — not complete.** The cached chart path materially improves AT-SPI focus timing, and all nine rapid transitions reach the expected AT-SPI focus state within their 300 ms windows. The visible Current chart ring is still missing in the 300 ms captures, and the isolated first focus takes longer than 300 ms to appear through AT-SPI. The acceptance criterion requires both accessible state and a visible ring.
- **P2 #23 — chart-range acceptance passes.** At both window sizes the padded summary, visible endpoint ticks, and chart accessible name agree on `25.007–25.023 °C`. Expanded chart details retain the exact f64 range. At 1000×700 the expanded explanatory paragraph needs a Results scroll to show all of its copy; the exact endpoints remain available and the scroll exposes the full paragraph without overlap.

## P2 #22 — 700,000 reports and focus response

The rebuilt binary completed a 700,000 s run at 1 s steps in 38.62 s wall time. The Results view reported **700,000 reports** and `Run #1`; the screenshot [high-complete-1256x756.png](high-complete-1256x756.png) preserves this state before the load edit. The design was 48 V, 24 Ω, 1000 Ah, with two 2 m copper AWG 12 conductors. Capacity was changed in memory to 1000 Ah before the run.

The three 300 ms Tab → Shift+Tab → Tab cycles produced **9/9 expected AT-SPI focus events by the next key**, with event latencies from **202.9 to 251.3 ms**. The per-key focus states also matched the expected chart or Results button by the deadline. See [driver.log](driver.log) and the [nine rapid sequence captures](cache-rapid-1-01-tab-forward.png).

That accessible result did not match the pixels at 300 ms: the rapid captures show the cyan ring still around **Results**, while AT-SPI already names **Current chart**. For example, [cache-rapid-1-01-tab-forward.png](cache-rapid-1-01-tab-forward.png) has no Current ring. In the isolated first-Tab check, the focus event callback arrived at **+336.65 ms**. The first focus-state poll showing Current is timestamped **+377.83 ms** in the log; it is stored in the driver field named `focus_at_300ms` because it was the first poll after the 300 ms checkpoint, so it does not establish that AT-SPI state had changed by 300 ms. The [300 ms capture](isolated-tab-300ms.png) still lacks the Current ring, while the [1 s capture](isolated-tab-1s.png) clearly shows it.

This is faster than the prior uncached high-history measurement, where the first isolated event was +658.8 ms and the first state poll showing Current was +655.3 ms ([prior baseline report](../results-focus-latency-wayland-2026-12-04/report.md)). The event callback improved by about 49%, but the initial focus still misses the 300 ms requirement and the ring takes longer to paint than the accessible state takes to publish.

The 1 s traversal did demonstrate the requested Current → Terminal/load → Current path with visible rings: Current → Terminal/load completed in **116.5 ms**, and Shift+Tab returned to Current in **115.4 ms** ([settled screenshots](settled-2.png), [settled-3.png)). There is a setup anomaly in the first recorded settled key: after `grab_focus()` on Results, AT-SPI reported Current before the key; the first Tab left it Current and its +44.6 ms focus callback named Results. I exclude that callback from the traversal result. The next two steps form the verified Current → Terminal/load → Current path.

**Recommended follow-up:** keep P2 #22 open. Measure and fix the first keyboard-focus presentation path so the visible focus ring paints within the same 300 ms budget as accessible focus. Include a pixel-level check in the acceptance test; do not count AT-SPI focus alone as a pass.

## P2 #23 — 12 Ω load and chart range

The Load resistance draft was changed to **12 Ω**, read back after each character at 300 ms spacing, applied in memory, and run to 3 s. The battery remained 1000 Ah. Run #2 completed with 3 reports; the chart and sample values are shown in [chart-12ohm-1256x756.png](chart-12ohm-1256x756.png).

At both 1256×756 and 1000×700, the Wire temp chart visibly shows the padded range `25.007–25.023 °C`; y-axis ticks show **25.007**, **25.015**, and **25.023 °C**. The AT-SPI chart name is identical at both sizes:

> Wire temp chart, Outbound · Cu AWG12, Return · Cu AWG12, 3 reports, 1–3 s, displayed Y range: 25.007–25.023 °C

The expanded detail paragraph reports the full-precision plotted range **25.006628987945888–25.022681073795944 °C**. At 1256×756 the expanded text fits in the visible panel ([chart-12ohm-details-1256x756.png](chart-12ohm-details-1256x756.png)). At 1000×700 the charts, legend, summary, and all three ticks remain visible without overlap ([chart-12ohm-details-1000x700.png](chart-12ohm-details-1000x700.png)); the full expanded paragraph appears after one Results scroll ([chart-12ohm-details-1000x700-scrolled.png](chart-12ohm-details-1000x700-scrolled.png)). Full accessible names and exact details are logged in [p23-capture.log](p23-capture.log).

One earlier synthetic typing attempt at **80 ms per character** left the draft at `1` after sending `12`. Retrying at **300 ms per character** showed `1`, then `12`, and the applied value and chart state confirmed the 12 Ω run. This points to the fast synthetic sequence as a harness limitation; no ordinary-cadence text-entry defect was reproduced.

No additional chart-range follow-up is indicated. The values and ticks agree, and the existing Results scroll reveals the full detail text at the smaller window size.

## Accessibility finding — hierarchy tree item Click

The first direct AT-SPI `Action.Click` on offscreen `Load: 24.00 Ω resistive` returned `true` but left Battery selected and Battery properties visible ([driver.log](driver.log), `selected-load-properties`). I then selected Battery, made Load visible and focused in the hierarchy, and repeated `Action.Click`. It again returned `true`, but Properties stayed on Battery; the log records Load as `showing=true`, `focused=true`, `load_property_after=null`, and Battery properties still present ([p23-retry.log](p23-retry.log)). Focusing the Load tree item and pressing Enter selected Load and exposed its resistance property, after which the simulation could continue.

**Recommended P1 #11 follow-up:** map AccessKit Click to the hierarchy item’s single selection action and test pointer, keyboard Enter/Space, and AT-SPI Click. Each should select exactly once, preserve focus, and leave the Results run intact. Include visible and offscreen cases; the visible focused-row reproduction shows this is not only an offscreen visibility issue.

## Evidence and limits

- [700,000 report and rapid/settled timing log](driver.log)
- [12 Ω edit, visible tree Click, and 3 s run log](p23-retry.log)
- [Chart details at both sizes](p23-capture.log)
- [Results scroll check](p23-scroll-check.log)
- Screenshots are native Wayland captures. At 1000×700 the window moved to `[228, 128]` when resized; the final screenshot was recaptured using that window geometry.
- The test used synthetic Hyprland shortcuts and AT-SPI. It did not measure physical keyboard input latency or separate compositor delivery, GPUI render time, AccessKit publication, and AT-SPI transport.
- AT-SPI emitted repeated `AddAccessible with unknown signature` warnings during attachment. The expected chart names and focus states were nevertheless available and recorded. AT-SPI `IsEnabled` was restored to `false` at the end of the capture sessions.
- The 700,000-report run was preserved in its screenshot before the in-memory 12 Ω edit. The current unsaved app state is Run #2 at 3 s, because P2 #23 runs after P2 #22. No project save was invoked.
