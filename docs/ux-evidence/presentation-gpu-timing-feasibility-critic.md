# Independent source review: presentation and GPU timing feasibility

**Review date:** 2026-12-06
**Reviewed:** `presentation-gpu-timing-feasibility.md` against the pinned Workbench, Bite GPUI/Linux/WGPU, gpui_interop, and wgpu sources.

## Result

The report's core API and measurement-boundary claims pass source review. The
optional GPUI profiler can support a bounded, input-independent redraw run
without a GPUI fork. Its frame interval and on-time/missed-refresh statistics
are callback-driven host submission/work measurements; they are not
compositor presentation timestamps, presentation-drop counts, or GPU execution
times. No application-facing `wp_presentation` path was found in the pinned
Linux platform.

## Verified claims

- Workbench does not currently enable the optional profiler feature in
  `prototypes/workbench-ui/Cargo.toml:26-29`. Bite GPUI re-exports the authoring
  API, and the feature-gated `Window::frame_duration_snapshot()` is public at
  `bite-gp-authoring-1.25.203/src/window.rs:4078-4087`.
- `Window::request_animation_frame()` schedules `on_next_frame` and notifies
  the current view for another frame at
  `bite-gp-authoring-1.25.203/src/window.rs:3030-3053`.
- GPUI's `present_start`/`present_end` bracket the call to
  `PlatformWindow::present`; `present_interval_histogram` records the interval
  between those host-side returns for active animations
  (`window.rs:4051-4065`, `profiler.rs:956-1004,1523-1556`).
- GPUI's work/missed-refresh estimates use the frame signal and the start of
  platform submission (`profiler.rs:898-940,1134-1157`). The estimate is
  therefore not proof that the compositor displayed a frame at that time.
- The Linux Wayland backend requests `surface.frame`, then classifies the
  renderer callback's boolean as a platform presentation state
  (`bite-gp-linux-1.25.203/src/linux/wayland/window.rs:2238-2254`). The
  `wl_callback.done` path is private and reconstructs a best-effort `Instant`
  from its millisecond timestamp (`client.rs:1741-1779`). A source search found
  no `wp_presentation` binding or feedback handler in the pinned Linux
  platform packages.
- `SceneRenderer::draw` explicitly allows renderers that cannot observe
  presentation to return `true` (`bite-gp-engine-1.25.203/src/renderer.rs:118-124`).
  The WGPU implementation returns true after `queue.present(frame)`
  (`bite-gp-wgpu-1.25.203/src/wgpu_renderer.rs:1363-1407`), so that result does
  not establish compositor display.
- GPUI's device request builds `required_features` without timestamp-query
  features (`bite-gp-wgpu-1.25.203/src/wgpu_context.rs:541-619`).
  `gpui_interop` returns the existing renderer device/queue for the Linux
  same-device path (`gpui_interop-0.2.1/src/adapter.rs:59-80`). wgpu's encoder
  timestamp method requires `TIMESTAMP_QUERY_INSIDE_ENCODERS` and its docs
  warn that backend/driver command reordering limits strict boundaries
  (`wgpu-30.0.2/src/api/command_encoder.rs:299-315`). Enabling timestamps in
  this viewport therefore requires a capability-checked GPUI device request
  change or another device path with different sharing tradeoffs.
- `Queue::on_submitted_work_done` is available, but its callback runs when a
  runtime poll observes completion and can delay that polling call; it is a
  queue-completion notification, not an isolated GPU-duration measurement
  (`wgpu-30.0.2/src/api/queue.rs:306-324`).

## Follow-up corrections for the measurement plan

1. The recommended next run in the feasibility report names the current
   3840×2160@30 Hz mode. Since the open P1 #4 follow-up is specifically about
   the earlier 60 Hz capture, include a controlled 1920×1080@60 Hz run and both
   established client sizes (1000×700 and 1256×756). Keep 30 Hz as a separate
   comparison if useful. Do not let the GPUI profiler's host-side metrics
   close the requirement for actual compositor presentation feedback.
2. Record that enabling `gpui/profiler` adds instrumentation to the run. Report
   the build feature and treat resulting timings as diagnostic measurements,
   not an uninstrumented production benchmark.
3. The standalone RTX 3080 adapter-enumeration result is stated in the report,
   but the probe is not checked in. This does not undermine the source finding
   that GPUI omits timestamp features; if adapter identity/capability is used
   as runtime evidence, capture it from the Workbench's actual shared device.

These are measurement-scope and reproducibility notes, not blockers to the
bounded GPUI profiler implementation. No source-level correction to the main
feasibility conclusion is required.
