# Fresh Workbench UX critic — round 56

## Outcome

I found no new actionable UI/UX issue and added no backlog task. The current
Workbench completed its one-hour run, exposed its charts and energy ledger at
the supported compact size, and kept selection feedback synchronized between
the hierarchy, inspector, and viewport.

This was a live interface review, not a physics validation. No project file was
opened, changed, or saved.

## Environment and method

- Revision: `3d7d8c66a168b80cc09d0833c8972f3d766b7f55`.
- Built with `cargo +1.97.1 build --manifest-path prototypes/workbench-ui/Cargo.toml`.
- Native Hyprland 0.57.2 / Wayland (`wayland-1`), HDMI-A-1 at 3840×2160,
  scale 1. The Workbench reported `xwayland=false` at both client sizes:
  1256×756 and 1000×700.
- Input was injected through AT-SPI actions and Hyprland `send_shortcut` /
  pointer dispatch. Physical keyboard/mouse and screen-reader speech were not
  tested.
- AT-SPI status and GNOME toolkit accessibility were temporarily enabled for
  inspection, then restored to their recorded `false` baseline. The screen
  reader stayed off.
- The built source and executable hashes are in
  [source-binary-sha256.txt](source-binary-sha256.txt); full interaction events
  are in [input-log.jsonl](input-log.jsonl).

## Flows reviewed

### One-hour run and retained reports

From the default unsaved demonstration project, **Run 1 hour** completed at
`3600.000 s` and retained 3600 reports. The Results view showed current,
terminal/load voltage, and outbound/return wire-temperature charts, their SI
units and actual report range. The final footer showed `1.992 A`, `47.841 V`,
`90.04%` SOC, `25.33 °C` for both wires, and residual
`−2.976060e−8 J` with no default tolerance. See
[hour-run-1256x756.png](hour-run-1256x756.png) and
[hour-run-1000x700.png](hour-run-1000x700.png).

At 1000×700, the chart-detail buttons extend below the initial Results viewport;
the pinned Results position and bounded scroll controls moved the charts fully
into view. The **Ledger** and **Tolerance** controls navigated to those
sections. This was expected scroll behavior; no control became unreachable.
The `End` shortcut moved from the plot start to the ledger section, and Home
returned to the plot start. See
[results-scroll-down-1000x700.png](results-scroll-down-1000x700.png) and
[results-end-from-top-1000x700.png](results-end-from-top-1000x700.png).

### Sample inspection and energy display

**Previous** moved the selection from sample 3600 to 3599 (`3599 s`). **Show
exact sample values** exposed the shortest-round-trip values for that retained
report: current `1.9915955384195454 A`, battery terminal voltage
`47.84067235692643 V`, load voltage `47.79829292206909 V`, and end-of-step wire
temperatures `25.327233609873584 °C`. The control identifies interval energy
totals as separate. The one-hour run and ledger remained unchanged.

Selecting watt-hours changed the ledger display while retaining joules in the
accessible value description. Battery chemical decrease displayed
`95.59659103878363 Wh`, equivalent to `344147.72773962107 J`.
An in-memory tolerance assessment with `1e−6 J` absolute and `1e−12` relative
showed **WITHIN TOLERANCE** for residual `−2.976059931825148e−8 J` and allowed
residual `1.688295e−6 J`. The tolerance UI explicitly states that it assesses
ledger residual only, not model fidelity. See
[energy-display-wh-1000x700.json](energy-display-wh-1000x700.json) and
[tolerance-pass-1000x700.png](tolerance-pass-1000x700.png).

### Library, selection, and viewport

At 1000×700 the Library showed its `More below · scroll or Tab` cue. Tab
focused the Battery card and scrolled it into view. Returning to Design and
selecting Load updated the inspector; a pointer click on the Battery preview
mesh then selected Battery in both the hierarchy and inspector. The 3600 s
result remained available. The default geometry-free project clearly displayed
`NOT TO SCALE` and `NO FIELD DATA`; its magnetic probe said routed geometry was
required. See [library-1000x700.png](library-1000x700.png),
[library-tab-step-1-1000x700.png](library-tab-step-1-1000x700.png), and
[viewport-pick-battery-1000x700.png](viewport-pick-battery-1000x700.png).

## Limits and cleanup

This pass did not test physical input devices, spoken screen-reader output,
high-DPI scaling, or route editing/measurement with an imported routed fixture.
The no-save in-memory tolerance and sample changes were discarded when the
Workbench closed.

Cleanup verification shows the original active workspace 4 and cursor
`(3839,1080)` restored, only the original Ghostty and Chrome windows remaining,
HDMI-A-1 still at 3840×2160/scale 1, and an unchanged Hyprland config hash.
AT-SPI and toolkit-accessibility are `false` again. Compare the paired
[workspace](workspace-before.json) / [after](workspace-after.json),
[client lists](clients-before.json) and
[after](clients-after.json), [monitor states](monitors-before.json) and
[after](monitors-after.json), [cursor states](cursor-before.json) and
[after](cursor-after.json), and config hashes.

All evidence files are listed in [SHA256SUMS](SHA256SUMS).
