# Fresh native Wayland review — energy display units (round 52)

**Date:** 2026-12-05 (America/New_York)
**Result:** Passed at 1000×700 and 1256×756. Backlog item 33 is complete. No distinct follow-up defect was found.

## Environment and setup

- Launched the current Workbench with `./prototypes/workbench-ui/run.sh` using Rust 1.97.1; the prototype binary SHA-256 is in [`environment.txt`](environment.txt).
- Hyprland 0.57.2, native Wayland (`xwayland=false`), HDMI-A-1 3840×2160 at scale 1. The Workbench PID was 248096 at logical `(100,100)`; it was checked at 1256×756 and 1000×700.
- Used the default, in-memory `48 V discharge bench` design and did not save a project. The one-hour run completed at 3600.000 s with 3600 retained reports; the selected sample stayed at 3600/3600 and t=3600 s throughout the unit changes.
- AT-SPI was enabled temporarily by setting toolkit accessibility and `org.a11y.Status.IsEnabled`; screen-reader preference remained false. The Workbench was closed after the review and the prior settings were restored.

## Selector, keyboard, and layout

At 1256×756, the default J option was selected. A synthetic pointer click selected Wh; a Right key selected kWh. At 1000×700, pointer clicks selected J and then Wh, and Right selected kWh. I then used Tab and Shift+Tab at both sizes: Tab left the selector and focused Battery capacity; Shift+Tab returned to the selected kWh radio. The AT-SPI tree showed one selected radio in each state. The visible unit choices stayed inside the Results area with gaps between options, and the focus outline remained visible. The selector and dashboard fit without overlap at both sizes.

The native AT-SPI tree exposed a named `Energy display units` container as a Panel with three Radio Button children. Selected options used full names such as “kilowatt-hours (kWh) selected for energy display”; unselected options used “Use … for energy display”. Exactly one child had the Selected state. On this Linux adapter, the container role is Panel; the individual radio roles and state are exposed. No audible screen-reader output was tested.

## Retained ledger values

The ledger heading changed to “values in J/Wh/kWh; stored in joules” as appropriate. All six list items remained present in AT-SPI at both sizes. Non-J names included the exact equivalent joule value. The negative residual retained its sign, and the wire storage and ambient terms remained labeled aggregate.

| Entry | J | Wh | kWh |
|---|---:|---:|---:|
| Battery chemical decrease | 344147.72773962107 | 95.59659103878363 | 0.09559659103878362 |
| Battery internal-resistance heat | 1142.338527279642 | 0.31731625757767834 | 0.0003173162575776783 |
| Load energy | 342701.5581839193 | 95.19487727331091 | 0.09519487727331091 |
| Wire stored heat · aggregate | 14.827233644932315 | 0.004118676012481198 | 0.0000041186760124811984 |
| Net wire-to-ambient convection · aggregate | 289.0037948069944 | 0.08027883189083178 | 0.00008027883189083178 |
| Numerical residual | −0.00000002976059931825148 | −0.000000000008266833143958745 | −0.000000000000008266833143958744 |

All three numeric columns are in the unit shown in the column heading. The final dashboard residual visibly changed to Wh and kWh (including `−8.266833e−12 Wh` and `−8.266833e−15 kWh`) and returned to J afterward. Comparison of the unit snapshots found the same six original joule values in J, Wh, and kWh at both window sizes.

## Tolerance and retained state

At both sizes, the tolerance panel remained explicitly joule-based and displayed **NO LIMIT · choose and apply both tolerances**. The absolute tolerance and relative fraction entries remained blank; their live AT-SPI Text character counts were zero and their placeholder remained `Optional`. The raw residual stayed `−2.976060e−8 J`; no tolerance was applied. The run status, retained sample, charts, wire temperatures, and ledger totals remained those of the same completed run. The selector was returned to J before closing the session.

At 1000×700, Results content is vertically scrollable; the ledger and tolerance controls are viewed in successive scroll positions. When their rows were in view, values, labels, and the selector fit without clipping or overlap. The shorter viewport does not show the entire ledger and tolerance panel simultaneously.

## Cleanup

Closed only the review Workbench and its `run.sh` launcher. Hyprland again showed only the original Ghostty client on workspace 1 at `(22,22)`, size 3796×2116. HDMI-A-1 remained 3840×2160 at scale 1, workspace 1 stayed active, and the cursor was restored to `(600,265)`. `toolkit-accessibility`, screen-reader preference, and AT-SPI `IsEnabled` all returned to false. The normalized before/after compositor snapshots match. No design values or project files were saved.

## Evidence

- [Completed one-hour Results view](complete-1256.png), [returned J view](returned-j-1256.png), [pointer-selected Wh](wh-1256-pointer.png), [keyboard-selected kWh](kwh-1256-keyboard.png), and [1000×700 kWh view](kwh-1000-keyboard.png).
- Ledger heading and initial rows at [1256×756](ledger-upper-kwh-1256.png); upper and middle ledger rows at [1000×700](ledger-upper-kwh-1000.png) and [1000×700 middle](ledger-part-1000-kwh.png).
- Joule tolerance controls with kWh selected at [1000×700](tolerance-kwh-1000.png) and [1256×756](tolerance-kwh-1256.png).
- [AT-SPI snapshots and input log](verification-summary.json), [live tolerance text/interface probe](tolerance-live-probe.json), and [`input-log.jsonl`](input-log.jsonl) preserve states, names, bounds, values, focus transitions, pointer/key actions, and timestamps.
- Before/after window, workspace, monitor, cursor, and accessibility state files plus SHA-256 manifests document cleanup and evidence integrity.

The pointer and keyboard events were synthesized through Hyprland; physical input devices were not used. This review inspected the actual AT-SPI tree but did not test Orca speech.
