# Independent workbench UX critique — round 24

**Date:** 2026-11-29<br>
**Compositor:** Hyprland 0.57.2, native Wayland (`xwayland=false`)<br>
**Display:** HDMI-A-1, 3840×2160 at scale 1 and 30 Hz<br>
**Client sizes:** 1000×700, 1256×756, and 1256×1000

## Scope and setup

This independent pass followed a task-based engineering workflow: select the outbound conductor, inspect its editable properties, find the command palette, run the one-hour example, inspect results and the energy ledger, and open the material/component Library. The test app ran alone on workspace 3. User windows on workspaces 1 and 2 stayed present. The built-in example was used; no project was opened or saved, and the clipboard was not accessed.

Real keyboard events came from `/tmp/electrocad-wtype/usr/bin/wtype`. A short-lived `/dev/uinput` device supplied pointer move, click, and wheel events to the isolated test client only; its source and binaries were removed at cleanup.

## Results

**Compact pass: hierarchy selection works.** At 1000×700, Tab moved focus from Battery to Outbound wire; Enter selected it and updated the inspector and viewport highlight. The Battery and Outbound rows remained visible. See [compact baseline](ux-evidence/workbench-round24-critic/01-compact-baseline.png), [Outbound keyboard focus](ux-evidence/workbench-round24-critic/02-battery-tab-focus.png), and [selected Outbound](ux-evidence/workbench-round24-critic/03-outbound-selected.png).

**Pass: command palette dispatches the one-hour run.** Ctrl+Shift+P opened the palette with visible reasons for unavailable simulation commands. Two Down events and Enter ran the one-hour model. The completed view showed 3,600 reports, current, terminal/load voltage, SOC, both wire temperatures, charts, and the energy residual. See [command palette](ux-evidence/workbench-round24-critic/06-command-palette.png) and [completed results](ux-evidence/workbench-round24-critic/07-run-from-command-palette.png).

**Pass with scrolling: wire inputs fit at wide size.** At 1256×756, wheel scrolling in Properties exposed material, AWG, length, initial temperature, shared ambient, and shared convection inputs with units and Apply controls. The inspector remains scrollable and the controls are legible. The Library also has pinned Design/Library tabs while its catalog content scrolls. See [scrolled wire inspector](ux-evidence/workbench-round24-critic/05-inspector-scrolled.png), [wide outbound panel](ux-evidence/workbench-round24-critic/04-wide-outbound.png), and [wide Library](ux-evidence/workbench-round24-critic/11-library-wide.png).

**Finding: thermal editor controls are not reachable by Tab from the selected wire.** The round-23 review's slow traversal reproduced this limitation: after selecting Outbound, Tab did not scroll the inspector to its offscreen fields and eventually focused an unrelated viewport control. Pointer-wheel scrolling is currently needed to reach the thermal Apply controls. This belongs under P1 #11, separate from the completed property-editor behavior in P1 #6. See the [round-23 traversal and controls report](ux-review-workbench-round23.md).

**Finding: wide-short Design hierarchy rows collapse out of view.** At 1256×756, after resizing the selected Outbound workbench and returning to Design, the panel showed “4 physical entities”, “Hierarchy”, then only a small dash; Battery/Outbound/Return/Load rows could not be seen. Wheel movement changed the content scroll but did not restore the tree rows. At compact 1000×700 the Battery and Outbound rows were visible, and at 1256×1000 all four rows appeared. This makes role selection difficult at a common short-wide size. See [short-wide hierarchy](ux-evidence/workbench-round24-critic/14-design-wide-return.png), [compact after resize](ux-evidence/workbench-round24-critic/15-compact-after-wide.png), and [wide-tall hierarchy](ux-evidence/workbench-round24-critic/16-wide-tall.png).

## Recommended follow-up

Track both findings under P1 #11 with concrete acceptance checks:

1. In Design at 1256×756, keep readable hierarchy rows available after selecting a role and after resizing from compact. The visible tree must include the selected role (or scroll it into view), and all four stable roles must remain reachable by pointer and keyboard. Retest at 1000×700 and 1256×1000 to guard the existing layouts.
2. With Outbound selected at 1000×700 and 1256×756, Tab/Shift+Tab should reach every wire input and Apply button in a predictable order, scroll the focused control and full focus ring into view, and preserve normal traversal out of the inspector. Applying a valid edit should retain the existing result-reset and t=0 feedback behavior.

The app otherwise presents the model limits and illustrative, not-to-scale viewport clearly. This review did not test screen readers, high-DPI transitions, active-worker locking, or physical geometry/picking.

## Cleanup

The test app was closed. Workspace 2 is active; the original clients on workspaces 1 and 2 remain present. The temporary pointer device was destroyed, its source and binaries were deleted, and no project or clipboard data was changed.
