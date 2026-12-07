# Wayland presentation feedback and wgpu timestamp feasibility

**Scope:** Read-only inspection of the pinned Workbench/GPUI sources and lockfile. No GUI was run and no source was changed.

## Findings

### Wayland `wp_presentation`

The pinned Linux backend already owns the Wayland connection, each `wl_surface`, and the event dispatch path. It requests `wl_surface.frame` before calling the renderer's present function (`bite-gp-linux-1.25.203/src/linux/wayland/window.rs`, `WaylandWindow::present`), then handles the callback in `client.rs`. That callback's 32-bit millisecond timestamp is converted to a `CLOCK_MONOTONIC` `Instant` when the event is received (`client.rs::frame_callback_signal_at`). It is a frame pacing callback, not feedback that identifies when a particular committed surface update appeared on screen. GPUI's `Window::present` times the synchronous platform-present call (`bite-gp-authoring-1.25.203/src/window.rs::Window::present`); it does not wait for a compositor presentation event.

The exact protocol is already represented by the locked `wayland-protocols 0.32.13` crate as `wp::presentation_time`; its XML says a feedback request associates with the next `wl_surface.commit`, and its `presented` event supplies the compositor's realized presentation time while `discarded` reports an update that was never displayed (`wayland-protocols-0.32.13/protocols/stable/presentation-time/presentation-time.xml`, requests/events around lines 73–90 and 200–263). The GPUI Linux crate already depends on `wayland-client` and `wayland-protocols` with client support (`bite-gp-linux-1.25.203/Cargo.toml`). I found no `wp_presentation` binding or feedback dispatch in the pinned backend.

There is no app-only route in this version: the application receives neither GPUI's `wl_surface` nor its Wayland connection. A correct implementation belongs in the Linux platform backend, where it can bind the optional global, request feedback immediately before the renderer commits that same surface, dispatch `presented`/`discarded`, and carry the result into a GPUI diagnostics API. It must tolerate compositors that do not advertise the protocol and preserve the advertised clock ID, output/refresh metadata, and discarded samples. This is a bounded platform integration patch, not a new protocol dependency, but maintaining it privately would be a small GPUI fork. The current compositor's global list was not checked because `wayland-info` is unavailable in this environment; live support should be capability-detected rather than assumed.

### wgpu GPU timestamps

The application already renders its viewport through `gpu_canvas`; `GpuCanvasContext::try_device::<WgpuRenderer>()` can return the window renderer's actual `(Arc<wgpu::Device>, Arc<wgpu::Queue>)` (`bite-gp-authoring-1.25.203/src/elements/gpu_canvas.rs::try_device`; `bite-gp-wgpu-1.25.203/src/wgpu_renderer.rs`, `GpuRenderer for WgpuRenderer`). The viewport builds and submits its own command encoder (`prototypes/workbench-ui/src/viewport.rs`, `Viewport::draw`). Therefore, if the shared device has timestamp queries enabled, the viewport can place query writes around its own GPU commands without a GPUI rendering fork. Those queries would measure the viewport command buffer, not GPUI's text/panel passes or display presentation.

The current shared device cannot use timestamp queries. `WgpuContext::create_device` starts with `required_features = Features::empty()` and conditionally enables dual-source blending, NV12, and adapter-specific texture formats; it never requests `TIMESTAMP_QUERY` (`bite-gp-wgpu-1.25.203/src/wgpu_context.rs`, `create_device`, around lines 541–575). wgpu 30 requires the feature at device creation. For timestamp writes on a command encoder it also requires the native `TIMESTAMP_QUERY_INSIDE_ENCODERS` feature; an implementation that writes inside render passes would additionally need `TIMESTAMP_QUERY_INSIDE_PASSES` (`wgpu-types-30.0.2/src/features.rs`, timestamp feature docs around lines 1624–1663 and 708–750). Timestamp units must be converted with `Queue::get_timestamp_period()`.

This is feasible as a capability-checked, opt-in extension to GPUI's device creation: request only the timestamp features present in `adapter.features()` when a diagnostic/runtime option is enabled, expose the enabled capability through the existing shared device, and otherwise report `unavailable`. The viewport can then bracket its own encoder work and resolve/map results asynchronously; blocking the UI thread for query readback would distort frame timing. A second application-created device is not an equivalent fallback: it cannot render into GPUI's same-device viewport texture or measure the actual submitted viewport work.

Feature availability alone does not establish useful timestamp precision or ordering. The pinned wgpu documentation says timestamp placement can depend on backend and driver, without a strict guarantee that values fall between all earlier and later commands. Any experiment must validate results and overhead on the active adapter/backend, describe the value as a backend-specific GPU timestamp estimate, and report unsupported or unusable results explicitly.

## Recommendation

Neither metric is available through the pinned app-facing GPUI API today. `wp_presentation` needs Linux platform ownership and a small diagnostics plumbing addition. GPU timing needs only an opt-in feature request in the shared wgpu device setup plus nonblocking query handling in the viewport; it is the smaller and more directly relevant follow-up for deciding whether this viewport is GPU-bound. Keep both disabled or explicitly unavailable where unsupported.

Do not add a permanent GPUI fork solely for diagnostics yet. After the current prepaint attribution task, a temporary feature-gated patch can test query support on the active adapter and measure the viewport's own command stream. If that measurement changes optimization decisions, propose a narrow upstream GPUI option and diagnostics event. Keep `wp_presentation` as a native Wayland capability-limited follow-up unless exact compositor presentation evidence is a release acceptance requirement. The release-gap item should remain open until either a bounded implementation is independently validated or the project explicitly accepts these platform/API limitations.

## Source checkpoints

- Workbench lockfile pins `wgpu 30.0.2` and `wayland-protocols 0.32.13` (`prototypes/workbench-ui/Cargo.lock`).
- Shared viewport device access: `bite-gp-authoring-1.25.203/src/elements/gpu_canvas.rs::GpuCanvasContext::{device,try_device}` and `bite-gp-wgpu-1.25.203/src/wgpu_renderer.rs::GpuRenderer for WgpuRenderer`.
- wgpu feature request: `bite-gp-wgpu-1.25.203/src/wgpu_context.rs::WgpuContext::create_device`.
- Viewport encoder boundary: `prototypes/workbench-ui/src/viewport.rs::Viewport::draw`.
- Wayland frame callback/present: `bite-gp-linux-1.25.203/src/linux/wayland/window.rs::WaylandWindow::present` and `bite-gp-linux-1.25.203/src/linux/wayland/client.rs::{frame_callback_signal_at,Dispatch<wl_callback::WlCallback>}`.
- Presentation protocol semantics: `wayland-protocols-0.32.13/protocols/stable/presentation-time/presentation-time.xml`.
