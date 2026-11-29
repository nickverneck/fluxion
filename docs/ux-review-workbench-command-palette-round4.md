# Workbench command palette UX review — native Wayland round 4

**Date:** 2026-11-29  
**Scope:** Live active and paused command availability for P1 #28 on Hyprland. No application source was changed.

## Setup

- Hyprland 0.57.2 on `HDMI-A-1`, 3840×2160, scale 1.
- The workbench ran on workspace 3 in a 1000×700 native Wayland window (`xwayland=false`). The existing clients on workspaces 1 and 2 were left in place.
- Opened `/tmp/electrocad-palette-round4/electrocad.json` and confirmed the project showed a 1000 Ah battery. The project was not saved.
- Set Run Until to 1,000,000,000 s. The worker uses 1 s fixed steps.

## Results

- **Active availability passed.** Run Until entered the live `Running asynchronously toward t = 1000000000.000 s` state. In the palette, Save project, Open project, Run 1 hour, and Run until target time were unavailable while running. Pause simulation and Cancel simulation were enabled without a disabled reason. Resume and Single Step were unavailable while running. See [active controls](ux-evidence/command-palette-round4/run-active.png) and [active palette](ux-evidence/command-palette-round4/palette-active.png).
- **Pause dispatch passed.** With Pause simulation selected, Return dispatched it. The workbench first reported `Pausing after the current fixed step...`, then reached a paused snapshot at 902,432.000 s with 902,432 reports. The battery cutoff had not occurred. See [selected Pause command](ux-evidence/command-palette-round4/pause-selected.png) and [pause response](ux-evidence/command-palette-round4/paused-state.png).
- **Paused availability passed.** The palette showed Pause simulation unavailable with the reason `Available only while simulation is running`. Resume simulation, Advance one simulation step, and Cancel simulation were enabled without disabled reasons. See [paused palette](ux-evidence/command-palette-round4/palette-paused.png).
- **Resume dispatch passed.** A second run was paused at 3,492 s. Clicking Resume simulation in the paused palette returned the worker to `Running asynchronously toward t = 1000000000.000 s`, retaining the same run and reports. See [paused state before resume](ux-evidence/command-palette-round4/recheck-paused-palette.png) and [resumed state](ux-evidence/command-palette-round4/recheck-resumed.png).
- **Cancel availability and dispatch passed.** The reopened active palette showed Cancel simulation enabled without a disabled reason. Clicking it first reported `Canceling after the current fixed step...`; the worker then reported `Canceled at t = 422404.000 s · session discarded` and retained a snapshot captured after cancellation. See [active palette](ux-evidence/command-palette-round4/recheck-active-palette-for-cancel.png), [pending Cancel](ux-evidence/command-palette-round4/recheck-canceled.png), and [canceled state](ux-evidence/command-palette-round4/recheck-canceled-final.png).
- **Escape and opener follow-up was not needed.** Round 3 functionally verified Escape followed by Return and Space reopening from the Commands header. That report noted the focus ring was not clear after pointer opening and Tab traversal to the header was not established; this round did not retest those visual/accessibility details.

## Cleanup and limits

Both disposable app sessions were closed without saving. The active workspace was restored to workspace 2; the original four clients remained on workspaces 1 and 2, and the monitor stayed at scale 1. Both runs stopped before cutoff: one was paused at 902,432 s and the follow-up was canceled at 422,404 s. This pass does not verify completion or cutoff for the 1e9 s target. It covers one Hyprland session, scale, and window size.

**Result:** The live active, pending Pause, paused, Resume, active Cancel, pending Cancel, and canceled states for P1 #28 are verified on this native Wayland setup. Focus-ring visibility and Tab traversal remain unverified.
