# Bounded GPUI profiler capture on native Wayland

**Date:** 2026-12-07
**Compositor:** Hyprland 0.57.2, native Wayland (`WAYLAND_DISPLAY=wayland-1`)
**Display:** HDMI-A-1 at 1920×1080 @ 60 Hz, scale 1
**GPU:** NVIDIA RTX 3080
**Workbench:** debug build with the opt-in `frame-pacing-profiler` feature

## Method

The Workbench was launched twice with
`ELECTROCAD_FRAME_PACING_DIAGNOSTICS=1`, first with
`ELECTROCAD_FRAME_PACING_WINDOW_SIZE=1000x700`, then with
`1256x756`. A temporary Hyprland Lua window rule floated and centered each
window at the requested size before its first Workbench frame. `hyprctl
clients` confirmed the actual logical client size, and `hyprctl monitors`
confirmed the 60 Hz mode and scale 1 during both runs.

Each run requested continuous redraws of the unchanged Workbench scene for
about three seconds, with a maximum of 240 requests. No pointer events were
injected. Project, camera, selection, and simulation state were not changed.
The profiler baseline was captured before the redraw run and subtracted from
the final histograms.

The feature enables GPUI's profiler instrumentation, which adds measurement
overhead. The workload redraws the full Workbench view, including its UI and
viewport; it does not isolate the GPU viewport from GPUI layout and painting.

## Results

| Client | Run duration | Redraw requests | GPUI present-call interval p50 / p95 | GPUI `Window::draw` wall time p50 / p95 | Frames on time / late | Missed refreshes |
|---|---:|---:|---:|---:|---:|---:|
| 1000×700 | 3023 ms | 67 | 43.123 / 50.135 ms | 41.222 / 47.055 ms | 0 / 64 | 128 |
| 1256×756 | 3044 ms | 63 | 46.465 / 50.692 ms | 44.368 / 46.137 ms | 0 / 60 | 120 |

The GPUI profiler classified the frames with a 16.667 ms refresh interval. The
instrumented full-window `Window::draw` wall time exceeded that interval in
both runs, and all measured frames were classified late. This is evidence that
the full Workbench redraw workload did not meet the configured 60 Hz work
budget in this capture. It does not identify whether layout, GPUI painting,
the offscreen viewport pass, or another stage caused the duration.

Raw summaries:

```text
[gpui-frame-pacing] workload=fixed-scene-continuous-redraw window_logical_px=1000x700 elapsed_ms=3023 redraw_requests=67 gpui_animated_present_call_interval=present_call_interval[n=62]_ms[min/mean/p50/p95/max]=42.336/44.096/43.123/50.135/60.064 gpui_window_draw_wall_time=window_draw[n=67]_ms[min/mean/p50/p95/max]=40.698/42.918/41.222/47.055/104.792 gpui_dirty_to_host_submission_wall_time=dirty_to_host_submission[n=65]_ms[min/mean/p50/p95/max]=41.288/42.618/41.779/47.317/51.151 compositor_presentation_timestamp=unavailable gpu_execution_time=unmeasured refresh_ms=16.667:frames_drawn=67,frames_on_time=0,frames_late=64,missed_refreshes=128,frames_unmeasured=1
[gpui-frame-pacing] workload=fixed-scene-continuous-redraw window_logical_px=1256x756 elapsed_ms=3044 redraw_requests=63 gpui_animated_present_call_interval=present_call_interval[n=58]_ms[min/mean/p50/p95/max]=44.630/47.185/46.465/50.692/61.407 gpui_window_draw_wall_time=window_draw[n=63]_ms[min/mean/p50/p95/max]=42.959/45.682/44.368/46.137/115.343 gpui_dirty_to_host_submission_wall_time=dirty_to_host_submission[n=61]_ms[min/mean/p50/p95/max]=43.581/45.330/44.990/46.825/53.281 compositor_presentation_timestamp=unavailable gpu_execution_time=unmeasured refresh_ms=16.667:frames_drawn=63,frames_on_time=0,frames_late=60,missed_refreshes=120,frames_unmeasured=1
```

## Interpretation and limits

These are instrumented GPUI draw and host-submission measurements paced by
Wayland `wl_surface.frame` callbacks. They are not exact compositor presentation
timestamps, presented FPS, or dropped-presentation counts. GPU execution time
is unavailable because GPUI's shared wgpu device does not request timestamp
query features. The standalone Vulkan adapter capability probe confirms that
this RTX 3080 supports timestamp queries, but does not establish the features
on the GPUI-created device.

The earlier viewport-only CPU capture measured `Viewport::draw` calls and CPU
call durations during synthetic pointer gestures; it averaged below 0.7 ms for
the full `Viewport::draw` call. That does not explain or contradict these
40–46 ms GPUI full-window draw durations, because the measurements cover
different code paths and workloads. See the [60 Hz gesture capture](../frame-pacing-wayland-60hz/report.md).

An initial attempt at 1000×700 was tiled beside the terminal, and Hyprland
reported a 931×1036 client. That attempt was discarded. A temporary floating
rule and pre-render Workbench size override produced the verified 1000×700
capture above.

The independent native Wayland walkthrough and repeated captures are in the
[critic report](critic/report.md). Source feasibility and independent API
review are documented in the [feasibility audit](../presentation-gpu-timing-feasibility.md)
and its [source critic](../presentation-gpu-timing-feasibility-critic.md).
