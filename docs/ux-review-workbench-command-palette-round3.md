# Workbench command palette UX review — native Wayland round 3

**Date:** 2026-11-29  
**Scope:** Fresh hands-on verification of P1 #28 on Hyprland. No application source was changed.

## Setup

- Hyprland 0.57.2 on `HDMI-A-1`, 3840×2160, scale 1.
- The temporary workbench ran on workspace 3 as native Wayland (`xwayland=false`), at a 1000×700 client size. The original clients on workspaces 1 and 2 were left in place.
- The run used the current P1 #28 working tree and Rust 1.97.1. The project was not saved.

## Results

- **Idle availability and pointer opening passed.** Clicking the Commands header opened the palette. At idle it showed Pause as “Available only while simulation is running,” Resume as “Available only when a resumable simulation session exists,” and Cancel as “No active or paused simulation to cancel.” See [idle palette](ux-evidence/command-palette-round3/header-pointer-open.png) and [shortcut-open palette](ux-evidence/command-palette-round3/idle-command-palette.png).
- **Escape, Enter, and Space passed functionally.** After opening from the Commands header and closing with Escape, both Return and Space reopened the palette from the restored opener. The first row, Save project, remained selected; the palette stayed open and no `electrocad.json` was created, so activation did not dispatch that row. See [Return](ux-evidence/command-palette-round3/header-return-opens.png) and [Space](ux-evidence/command-palette-round3/header-space-opens.png). The focus ring itself was not clearly visible after a pointer-opened dialog, and Tab traversal to the Commands header was not established in this round.
- **No-match feedback passed.** Pasting `zzz` displayed “No matching commands.” See [no-match state](ux-evidence/command-palette-round3/no-match-at-cutoff.png).
- **A live Run Until started, then reached battery cutoff before the active palette could be inspected.** With the target set to 1,000,000,000 s, the workbench visibly reported “Running asynchronously toward t = 1000000000.000 s”; Pause and Cancel were enabled. By the next palette capture, the run had stopped at the battery SOC cutoff at 34,344.32257497555 s, with 34,345 reports and SOC 5%. See [running state](ux-evidence/command-palette-round3/simulation-running.png) and [cutoff result](ux-evidence/command-palette-round3/cutoff-after-palette-attempt.png).
- **Cutoff availability passed.** The palette showed Run Until, Resume, and Single Step unavailable after the cutoff event; Pause said it is available only while the simulation is running; Cancel remained available. See [cutoff reasons](ux-evidence/command-palette-round3/cutoff-command-availability.png).

## Limits and follow-up

The live active palette, pending Pause, paused-session Resume/Cancel, and pending Cancel states were not captured. The worker reached cutoff before the palette filter and capture could complete. The active/pending/paused availability states therefore remain supported by the table-driven regression tests only; they are not claimed as hands-on verified. An optional temporary capacity edit did not apply reliably, so no altered-capacity run is reported.

The test app was closed without saving, discarding the temporary 1e9 s target and cutoff results. The session returned to workspace 2; the monitor remained at scale 1. The original four clients remain on workspaces 1 and 2 with their initial positions and sizes, and the temporary workspace-3 client is gone. `electrocad.json` was not created.

**Result:** Header pointer activation, post-Escape Return/Space activation, idle and cutoff reasons, and no-match feedback passed on native Wayland. P1 #28 remains open for live active, pending, and paused command availability; tab traversal and focus-ring visibility remain unverified.
