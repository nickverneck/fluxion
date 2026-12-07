# Native Wayland GPUI profiler critic

Date: 2026-12-07

## Setup

- Hyprland 0.57.2, native Wayland (`xwayland=false`), output `HDMI-A-1` at 1920×1080, scale 1, 60.000 Hz.
- Ran the feature-enabled debug application through `prototypes/workbench-ui/run.sh` with `ELECTROCAD_FRAME_PACING_DIAGNOSTICS=1` and the size-specific `ELECTROCAD_FRAME_PACING_WINDOW_SIZE`.
- Temporary floating window rules placed each client on workspace 4. `hyprctl clients` confirmed 1000×700 at (460,190) and 1256×756 at (332,162), both floating and native Wayland.
- The [raw GPUI summaries](gpui-summaries.txt) preserve the exact emitted lines. The [1000×700 captures](1000x700-static.png) and [interaction follow-up](1000x700-outbound-responsive.png) and the [1256×756 captures](1256x756-static.png) and [interaction follow-up](1256x756-outbound-scroll-responsive.png) show the app after profiling and during responsiveness checks.

## Profiler results

The fixed-scene diagnostic completed in about three seconds at both sizes. At 1000×700 it recorded 67 redraw requests, with a GPUI `window_draw` mean of 42.294 ms and p95 of 42.336 ms. At 1256×756 it recorded 64 redraw requests, with a `window_draw` mean of 44.732 ms and p95 of 44.466 ms. GPUI classified 0 frames on time, 64/61 late, and 128/122 missed refreshes respectively against the 16.667 ms refresh interval.

These values are from the optional `gpui/profiler` build feature, so profiler instrumentation affects the measured workload. They describe GPUI's host-side callbacks and estimates. `compositor_presentation_timestamp=unavailable` and `gpu_execution_time=unmeasured`; this run does not establish actual presented FPS, compositor frame delivery, or GPU execution time.

## UI inspection

At both client sizes, the static scene remained visible after the three-second workload completed. The central viewport, fit/reset actions, simulation controls, and result cards fit; the left hierarchy and right property inspector expose scroll controls. The application stayed responsive: I selected Outbound and observed its inspector update at each size without saving the project or running the simulation. At 1000×700, Properties Down revealed the lower conductor-size property; at 1256×756, hierarchy Down revealed Return and Load while Outbound remained selected. The tested content stayed readable; other inspector rows and assistive-technology behavior were not part of this check.

No additional profiler summary appeared during a five-second static observation after each run. The diagnostic had already stopped requesting redraws; this is a UI stability observation, not a measurement of idle CPU use or a compositor presentation count.

## Cleanup

The app was closed, both temporary window rules were disabled, and workspace 1 was restored. The monitor was restored and verified at 3840×2160, 30.000 Hz, scale 1, position (0,0). No project file was saved, no design or simulation state was edited, and no simulation was run.
