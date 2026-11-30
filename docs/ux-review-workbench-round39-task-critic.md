# Round 39 independent task-based UX critique

Date: 2026-11-30

## Scope and setup

I walked through a conductor edit, one-hour run, result inspection, resize, and command-palette workflow on the native Wayland workbench. Hyprland 0.57.2 ran at scale 1; the app was an `xwayland=false` client isolated on workspace 3. I used the built-in project and did not save a project or change persistent user files. The viewport and run results were inspected as UI behavior only, not as a physics validation.

## Results

- **Select and edit Outbound at 1000×700:** Tab and Enter selected Outbound. Right Arrow selected Aluminum and updated the material profile range to 20–100 °C and the hierarchy summary; Left Arrow returned to Copper. Tab traversal reached the length input. Replacing 2.00 m with 2.10 m and activating Apply updated the hierarchy summary and reported that the next run starts at t = 0 s. The Copper assignment remained selected after Apply.
- **Run and inspect results at 1000×700:** The command palette filtered `Run 1 hour` to one row. Enter ran the 3600 s target to completion within the 0.5 s observation window. The workbench showed Run #1, 3600 reports, time axes through 3600 s, and final metrics: 1.992 A, 47.841 V, 90.04% SOC, 25.33/25.33 °C wire temperatures, and a −2.789e−8 J energy residual. The stop was target completion; no battery cutoff occurred.
- **Inspect the energy ledger:** Scrolling the Results panel exposed battery chemical decrease (3.4414101e5 J), battery internal-resistance heat (1.1422883e3 J), load energy (3.426864e5 J), aggregate wire stored heat (1.519724e1 J), net wire-to-ambient convection (2.962158e2 J), and numerical residual (−2.788602e−8 J). The chart header says to scroll for the ledger.
- **Resize to 1256×756:** The same completed result showed the ledger, residual, and footer metrics without overlap. The tolerance editor continues below the Results panel fold and is reachable by scrolling.
- **Open and close the palette without dispatch:** At 1256×756, clicking Commands opened the palette with Save project selected but did not activate it. Escape closed the palette, returned visible focus to Commands, and left the workbench Ready with no run started.

## Follow-up task

A fresh launch displayed `UNSAVED CHANGES` in the header and `Unsaved` in the project panel before any user interaction. After applying the 2.10 m edit, those same labels remained. Because the current prototype supports project editing and saving, the indicator does not distinguish a never-saved starting design from changes made since a saved baseline. I added a P2 backlog task to label these states separately and verify the transition at both window sizes.

## Evidence

- [Fresh state, 1000×700](ux-evidence/workbench-round39/01-initial-1000x700.png)
- [Outbound selected](ux-evidence/workbench-round39/03-outbound-selected.png)
- [Aluminum selection and profile update](ux-evidence/workbench-round39/08-aluminum-arrow-selection.png)
- [Length draft](ux-evidence/workbench-round39/11-length-draft.png)
- [Applied length and t=0 status](ux-evidence/workbench-round39/12-length-applied-1000x700.png)
- [Copper assignment retained after Apply](ux-evidence/workbench-round39/13-material-after-apply.png)
- [Run completion and metrics](ux-evidence/workbench-round39/16-run-active-or-complete-1000x700.png)
- [Energy ledger, first portion](ux-evidence/workbench-round39/17-energy-ledger-1000x700.png)
- [Energy ledger and residual](ux-evidence/workbench-round39/18-energy-ledger-bottom-1000x700.png)
- [Completed results at 1256×756](ux-evidence/workbench-round39/19-wide-scrolled-ledger-1256x756.png)
- [Command palette open](ux-evidence/workbench-round39/21-wide-palette-open.png)
- [Palette closed without dispatch](ux-evidence/workbench-round39/22-wide-palette-closed.png)

## Limits

This pass checks navigation, visible model/UI state, and result presentation. It does not validate the simulation equations, material accuracy, cutoff behavior, screen-reader output, high-DPI Wayland behavior, or long-duration stability. The result is explicitly the prototype's lumped model output.
