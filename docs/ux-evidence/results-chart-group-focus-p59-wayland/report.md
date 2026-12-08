# Results chart-group focus: fresh native Wayland review

## Outcome

P2 #59 passes on native Hyprland Wayland at 1000×700 and 1256×756. A one-hour run completed in about five seconds and retained 3,600 reports. The density chart showed the Outbound and Return Cu AWG12 average-current-density series, A/m² units, displayed time and Y ranges, and the lumped-average/local-cylinder distinction.

Compositor-injected Tab and Shift+Tab reached all four chart groups in both directions. Every focused group remained inside the Results viewport with at least 15 px of vertical clearance at compact size and 24 px at wide size. The full-width density card kept its 100 px graph layout region, both series labels, range and time labels, and disclosure. Space opened density details; Tab reached exact sample values; Shift+Tab returned to the still-open details control. At 1000×700, AT-SPI Click also opened the density details and left the toggle focused.

| Window | Results viewport | Current | Terminal/load | Wire temp | Current density |
|---|---|---|---|---|---|
| 1000×700 | `[176,121,602,360]`, bottom 481 | `[176,197,195,246]` | `[379,197,196,269]` | `[583,197,195,269]` | `[176,197,602,246]` |
| 1256×756 | `[244,121,712,412]`, bottom 533 | `[244,197,232,266]` | `[484,197,232,289]` | `[724,197,232,289]` | `[244,197,712,312]` |

The fixed fidelity banner begins at y=487 in compact mode and y=543 in wide mode. Chart outlines are horizontally flush with the scroll viewport because the cards use its full width; their painted borders remain visible inside the viewport. The shortest vertical clearance is 15 px (temperature card at 1000×700).

The four disclosure controls and exact-sample control also stayed visible. At 1000×700 the density disclosure and sample bounds were `[181,444,592,31]` and `[185,444,584,31]`, ending at y=475. At 1256×756 both ended at y=527, six pixels above the viewport bottom. Screenshots and AT-SPI snapshots are in this folder; the focused density captures are [compact](group-tab-4-1000x700.png) and [wide](group-tab-4-1256x756.png).

Project title and completed-run state stayed unchanged during focus traversal. All 3,600 reports and all eight cumulative energy-ledger entries matched exactly before and after focus navigation; [the state comparison](state-invariance.json) records these checks. Sample navigation intentionally moved the selected report from 3600 to 3595 across the repeated review steps; it did not change the cumulative ledger.

## Additional compact Results finding (P3, non-blocking)

At 1000×700 while the density chart group is focused, the `Y* is the displayed axis range after plot padding…` help paragraph is partly clipped at the bottom of the Results viewport. In [the focused density capture](group-tab-4-1000x700.png), muted-text pixels occupy x=187–752 and y=472–480; the viewport ends at y=481 and the fixed banner starts at y=487, so only the beginning of the wrapped explanation is visible. One Results-down action scrolls past it. This is not a blocker because the chart already states its displayed range and the accessible chart name includes it. The backlog did not contain a duplicate at review time. Consider moving this explanation above the chart row or into the chart’s details copy so it is not presented as a clipped fragment.

## Build and environment

- Source SHA-256: `bb6003bc22a543f5f7120c4f759d64e95273bb047e892dd150b7d32d392f1656`.
- Rust: 1.97.1. Hyprland: 0.57.2. `WAYLAND_DISPLAY=wayland-1`; scale 1; native client reported `xwayland=false`.
- PID 869910 ran `/home/nick/dev/fluxion/target/workbench-ui/debug/electrocad-workbench-prototype`; executable and `/proc/PID/exe` SHA-256: `f0cd3c6cc22f03ac6a4f1b137abceeba7436b02eeda34075f189dba34e0c9cf6`.
- Input was compositor-injected. Physical keyboard use and spoken screen-reader output were not tested.
- The test-owned process was closed without saving. Workspace 4, monitor configuration, original clients, cursor `(3839,1080)`, toolkit accessibility, screen-reader preference, and `org.a11y.Status.IsEnabled` were restored. [Restoration check](restoration-check.json) and the SHA-256 manifest record the evidence.
