# Fixed-scene Viewport CPU capture: independent Wayland review

**Date:** 2026-12-07
**Result:** Pass for four native Wayland captures, output integrity, and the brief interaction check.
**Scope:** Independent run and UX review; this is not a source-code review.

## Setup and method

- Hyprland 0.57.2, `WAYLAND_DISPLAY=wayland-1`, scale 1. The Workbench client reports `xwayland=false` in the saved Hyprland client snapshots.
- The HDMI-A-1 output was temporarily set to 1920×1080@60 for this capture and restored to its original 3840×2160@30 mode afterward.
- Four separate launches used `prototypes/workbench-ui/run.sh`, `ELECTROCAD_FRAME_PACING_DIAGNOSTICS=1`, and the exact size-specific `ELECTROCAD_FRAME_PACING_WINDOW_SIZE` value. An ephemeral Hyprland float/center rule produced exact 1000×700 and 1256×756 logical clients. The rule was disabled after capture; no Hyprland config file was changed.
- The fixed-scene diagnostic requested continuous redraw for about three seconds. No pointer events were injected during any measured batch. The pointer was used only after a batch completed to select Outbound wire for the non-mutating responsiveness check.
- Each raw log has exactly one `[frame-diagnostics]` viewport summary and one `[gpui-frame-pacing]` summary. Each viewport summary reports 60 calls, 60 successes, 0 failures, and a complete batch; each has 59 draw-entry intervals and 60 samples for each method timing. The feature's partial and unavailable output paths were not exercised in this live capture.

## Results

All times are milliseconds. `Viewport::draw` and its subphases are CPU wall time. GPUI phase values are the debug profiler's instrumented host-side timings.

| Client | Run | Viewport draw mean / p95 / max | Prepare / submit-call / paint-texture means | GPUI paint mean / p95 | `Window::draw` mean / p95 | Redraw requests; on-time / late / missed |
|---|---|---:|---:|---:|---:|---:|
| 1000×700 | A | 0.649 / 0.703 / 1.440 | 0.513 / 0.119 / 0.014 | 11.782 / 34.852 | 41.922 / 41.550 | 67; 0 / 64 / 128 |
| 1000×700 | B | 0.655 / 0.706 / 1.456 | 0.519 / 0.120 / 0.014 | 11.882 / 35.058 | 42.580 / 43.581 | 67; 0 / 64 / 128 |
| 1256×756 | A | 0.653 / 0.686 / 1.503 | 0.513 / 0.120 / 0.017 | 13.326 / 37.925 | 44.948 / 44.859 | 64; 0 / 61 / 122 |
| 1256×756 | B | 0.659 / 0.713 / 1.548 | 0.518 / 0.121 / 0.017 | 13.210 / 37.851 | 44.686 / 44.368 | 64; 0 / 61 / 122 |

The sum of the three reported viewport subphase means (prepare/encode, queue-submit call, and `paint_texture` call) differs from the reported full `Viewport::draw` mean by 0.002–0.003 ms in each run. Across the two runs at each size, the full draw mean was 0.652 ms at 1000×700 and 0.656 ms at 1256×756. The GPUI paint phase averaged 11.832 ms and 13.268 ms, respectively. The viewport method is about 5% of those paint means in this workload; these independent summaries are not paired per frame, so that ratio is only a scale comparison, not a per-frame attribution.

These measurements show that the timed `Viewport::draw` CPU method is much shorter than the surrounding GPUI paint phase in this fixed scene. They do not measure GPU execution. `cpu_queue_submit_call` is CPU time spent making the queue submission call, and `cpu_paint_texture_call` is CPU time spent in that method. The draw-entry interval is not a compositor presentation interval. GPUI's zero-on-time result is its profiler classification against 16.667 ms, not a count of frames actually presented by the compositor. Both compositor presentation timestamps and GPU execution duration remain unavailable.

## UI check and state

After each size's captures, the static Workbench remained visible. A synthetic Hyprland click selected Outbound wire at 1000×700 and 1256×756; both screenshots show the selected hierarchy row and updated Properties panel/viewport highlight. The Project panel stayed clean, the simulation remained `Ready`, and no project save or simulation run was performed. A five-second static observation after the final 1256×756 selection produced no additional diagnostic output. This was a brief responsiveness and layout check, not a comprehensive UX or assistive-technology audit.

## Restoration and discarded setup attempt

The final snapshots confirm HDMI-A-1 at 3840×2160@30, scale 1, workspace 1 active, only the original Ghostty window open, and the cursor at its starting coordinate `(493, 491)`. The app was closed after the completed summaries, and the temporary runtime window rule was disabled. No project or persistent display configuration was changed.

The first 1000×700 launch briefly tiled at 931×1036 before the runtime float rule was in place. Its screenshot is named `discarded-initial-tiled-size.png` and is excluded from the results. That launch's temporary log was overwritten by the corrected, exact-size 1000×700 run; no metric from it is used here.

## Evidence files

- `run-1000-a.log`, `run-1000-b.log`, `run-1256-a.log`, `run-1256-b.log`: exact application output, including build/termination lines and both diagnostic summaries.
- `run-1000-a.png`, `run-1000-b.png`, `run-1256-a.png`, `run-1256-b.png`: client screenshots after each measured batch.
- `run-1000-a-interaction.png`, `run-1256-b-interaction.png`: post-capture selection responsiveness checks.
- `run-*-clients.json`: client geometry and native Wayland status for each run; `monitor-capture-start.json` records the temporary 60 Hz mode.
- `monitor-after.json`, `clients-after.json`, `workspace-after.json`, `cursor-after.txt`, `desktop-after.png`: restored desktop state.
- `SHA256SUMS.txt`: SHA-256 for every other file in this evidence directory.
- The separate [viewport CPU recorder source review](../viewport-cpu-capture-source-review.md) passed before this live run.
