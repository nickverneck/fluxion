# Independent GPUI prepaint and Workbench UX critic

**Date:** 2026-12-07
**Result:** Both requested independent captures completed; desktop state restored.

## Capture and timing check

I used the retained temporary GPUI-instrumented binary in
`/tmp/electrocad-gpui-prepaint-target` without editing source or persistent
Hyprland configuration. Both runs used the native Wayland session
(`WAYLAND_DISPLAY=wayland-1`, Hyprland instance recorded in
`session-environment.txt`). The active output throughout was HDMI-A-1, monitor
0, 3840×2160 at 30 Hz, scale 1, workspace 1. Each Workbench client snapshot
reports `xwayland=false`, monitor 0, workspace 1, and the requested logical
size.

Each run used
`ELECTROCAD_FRAME_PACING_DIAGNOSTICS=1`,
`ELECTROCAD_GPUI_PREPAINT_DIAGNOSTICS=1`, and its matching
`ELECTROCAD_FRAME_PACING_WINDOW_SIZE`. No input was sent during sampling. Each
log contains exactly one GPUI summary and 60 values in each of the four
same-sample prepaint categories.

| Client size | Draw events | Attribution samples | Compute layout mean | Bounds/recursive mean | Surrounding mean | Same-sample prepaint mean | Whole-phase mean |
|---|---:|---:|---:|---:|---:|---:|---:|
| 1000×700 | 65 | 60 (5 dropped) | 23.808 ms | 1.510 ms | 0.013 ms | 25.331 ms | 25.284 ms |
| 1256×756 | 61 | 60 (1 dropped) | 25.335 ms | 1.636 ms | 0.014 ms | 26.986 ms | 26.976 ms |

The component sums close to the matched prepaint means; the 1256×756 displayed
sum differs by 0.001 ms due to rounding. `Window::compute_layout` contributes
about 94% of matched root prepaint in both runs, repeating the dominant-cost
finding from the earlier captures. As documented by the temporary source, this
bucket contains the GPUI wrapper, Taffy work, and measure callbacks; the
bounds/recursive bucket is not pure element-hook time.

Both fresh logs report `refresh_ms=33.333`, matching the unchanged 30 Hz
HDMI-A-1 mode. The earlier capture set temporarily used 1920×1080 at 60 Hz,
which explains its 16.667 ms refresh interval. This difference comes from the
active output mode, not the Workbench client size. These are CPU profiler
measurements; neither set reports GPU execution duration or compositor
presentation timestamps.

## Workbench UX walkthrough

At both sizes I used the Workbench’s displayed Down/Up keyboard navigation to
select **Outbound wire**, checked that the inspector changed to wire
properties and the corresponding 3D conductor highlight updated, then returned
selection to **Battery**. The project stayed at **NEW PROJECT**, simulation
status stayed **Ready**, and I did not save or run the simulation. The pointer
remained at (493, 491).

No panel overlap or geometry escaping the window appeared. There is a compact
layout visibility issue worth tracking: at 1000×700 the hierarchy header says
“4 roles” while only Battery and Outbound wire are visible; at 1256×756 the
Return wire row is partly cut by the hierarchy viewport. On wire selection,
the inspector’s conductor-size field and Apply control begin at or below the
bottom edge at 1000×700. The UI has small up/down scroll controls, but the
partially visible row and clipped property controls do not make overflow and
the controls’ effect clear.

**Suggested backlog task:** Improve compact hierarchy and inspector
overflow. Keep the selected row and active property visible, provide a clear
scroll position/overflow cue, and verify that all four roles and the wire
material, gauge, and Apply controls are discoverable at 1000×700 and 1256×756.
Screenshots: `ux-1000-battery-crop.png`,
`ux-1000-outbound-selected-crop.png`, `ux-1256-after-arrow-crop.png`, and
`ux-1256-battery-restored-crop.png`.

## Restoration

The before/after monitor, client, and active-workspace JSON snapshots compare
identically. Only the original Ghostty client remains (same PID, workspace,
position, and size); the active workspace is 1. The cursor remained at
(493, 491), and the Hyprland configuration SHA-256 remained
`c83df941c573ceb21a32035e1af90b341a95a489945528644d0dc162ae0b7bfa`. No
persistent desktop configuration was changed. `SHA256SUMS.txt` covers this
report and the retained logs, screenshots, and snapshots.
