# Wayland presentation and GPU timestamp feasibility: source review

**Result:** Pass with one GPU timestamp interpretation caveat. This was a
read-only review against the pinned sources and lockfile; no GUI was run and
no product code was changed.

## Findings

- The lockfile pins wgpu `30.0.2` and `wayland-protocols 0.32.13`. The pinned
  Linux backend depends on `wayland-protocols` with the `client` feature, but
  does not bind or dispatch `wp_presentation`. It owns the Wayland connection
  and surface. The application receives neither, so an app-only presentation
  feedback path is not available through this GPUI API.
- `WaylandWindow::present` requests `wl_surface.frame` and calls the renderer.
  GPUI's `Window::present` measures that synchronous platform call. The
  backend's callback timestamp is captured on receipt and used for frame
  pacing; it is not compositor feedback tied to the commit. The memo correctly
  distinguishes it from `wp_presentation`'s per-update `presented` or
  `discarded` events and clock ID.
- The memo's suggested integration point is sound: an optional backend binding
  can request feedback before the renderer commits that same surface update,
  then report the asynchronous event through a diagnostics API. The active
  compositor's global advertisement remains unverified, as the memo states;
  capability detection is required.
- `GpuCanvasContext::try_device::<WgpuRenderer>()` returns the renderer's
  shared wgpu device and queue. On native Linux, `WgpuRenderer` obtains them
  from GPUI's shared `WgpuContext`. `Viewport::draw` creates and submits its
  own command encoder, so it can bracket its own viewport command stream if
  device creation enables the relevant feature. This would not include GPUI's
  text, panel, or final surface composition passes.
- `WgpuContext::create_device` currently requests no timestamp features.
  wgpu `30.0.2` requires `TIMESTAMP_QUERY` and
  `TIMESTAMP_QUERY_INSIDE_ENCODERS` for encoder timestamp writes; writes
  inside a render/compute pass additionally need
  `TIMESTAMP_QUERY_INSIDE_PASSES`. Timestamp values use the queue's reported
  timestamp period. The memo correctly calls for checking adapter capabilities,
  requesting features at device creation, and resolving/mapping results without
  blocking the UI thread.

## Caveat to carry into any implementation

`CommandEncoder::write_timestamp`'s pinned wgpu documentation says there is
no strict guarantee that timestamps fall after all previously recorded
commands and before later commands; behavior depends on backend and driver.
Feature availability alone therefore does not establish useful precision or
ordering. A follow-up must validate the query results and overhead on the
active adapter/backend, report unsupported or unusable results explicitly,
and describe the measurement as a backend-specific GPU timestamp estimate.
This is not a blocker for the memo's proposed capability-checked experiment.

## Recommendation review

The recommendation to test viewport GPU queries first is proportionate: the
same-device command encoder is available without changing GPUI's overall
render path, while compositor presentation feedback requires a Linux backend
patch plus event plumbing. Neither should be presented as exact presentation
or cross-device timing. Deferring a maintained GPUI fork until an experiment
shows ongoing diagnostic value is justified.

Source checkpoints: `prototypes/workbench-ui/Cargo.lock`; pinned
`bite-gp-linux-1.25.203/src/linux/wayland/window.rs` and `client.rs`;
`bite-gp-authoring-1.25.203/src/window.rs` and `elements/gpu_canvas.rs`;
`bite-gp-wgpu-1.25.203/src/platform_renderer.rs` and `wgpu_context.rs`;
`wgpu-30.0.2/src/api/command_encoder.rs`;
`wgpu-types-30.0.2/src/features.rs`; and the locked presentation-time XML.
