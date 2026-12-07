# Presentation and GPU timing feasibility

**Date:** 2026-12-06
**Pinned UI stack:** Bite GPUI 1.25.203 (`gpui`), `gpui_interop` 0.2.1, Bite WGPU renderer 1.25.203, wgpu 30.0.2.
**Runtime target:** Hyprland on native Wayland, 3840×2160 @ 30 Hz (current session); NVIDIA GeForce RTX 3080, driver 620.85.02.

## Findings

The current stack can measure a controlled, input-independent animation at the host level. GPUI exposes `Window::on_next_frame` / `request_animation_frame`; the Workbench can use one of these to animate a deterministic camera path and request each following frame without synthetic pointer events. The optional `gpui/profiler` feature exposes a public `Window::frame_duration_snapshot()` with draw duration, dirty-to-host-present-call-return duration, and intervals between animation submission-call returns. The Workbench currently does not enable that feature.

These measurements do **not** report the moment a Wayland compositor displayed a frame. `Window::present` measures the host call that invokes `PlatformWindow::present`; the Wayland implementation reports success when the renderer's `draw` closure returns true. The WGPU renderer returns true immediately after `queue.present(frame)`. The profile's `present_end` and `present_interval` values therefore describe host-side submission return times. They must not be presented as compositor presentation timestamps or a definitive dropped-frame count.

The Wayland backend does request `wl_surface.frame` callbacks and uses their `done` event to pace subsequent frame work. It converts the callback's 32-bit millisecond value into a best-effort monotonic `Instant` and supplies it as the frame signal used by the profiler's on-time/missed-refresh estimates. This is a usable frame-cadence signal, but the pinned platform source does not bind `wp_presentation` or expose presentation feedback to the Workbench. The raw callback is private to the Wayland backend; the optional GPUI snapshot exposes only aggregate host-side results.

wgpu 30 provides both timestamp-query and queue-completion APIs. A local read-only wgpu Vulkan adapter enumeration found `NVIDIA GeForce RTX 3080`, `backend=Vulkan`, `device_type=DiscreteGpu`, vendor `0x10de`, device `0x2206`, and adapter support for `TIMESTAMP_QUERY`, `TIMESTAMP_QUERY_INSIDE_ENCODERS`, and `TIMESTAMP_QUERY_INSIDE_PASSES`. This was a fresh, forced-Vulkan wgpu enumeration, not a query of GPUI's already-created device. `vulkaninfo` is not installed in this environment.

GPUI's WGPU device creation does not request timestamp-query features, so they are not enabled on the device shared with the viewport. `gpui_interop` deliberately returns the window renderer's existing device and queue on Linux; it does not create another device for the same-device imported-texture path. Adding viewport GPU timestamps therefore needs a GPUI device-request change (ideally optional and capability-checked) or a maintained GPUI fork. On this RTX 3080/Vulkan adapter, the necessary adapter capabilities are present; availability on other adapters remains capability-dependent.

## What each timing measures

| Signal | Reachable now? | Meaning and limits |
|---|---|---|
| `Viewport::draw` entry intervals | Yes; existing debug diagnostic | Time between entering viewport draws. Existing samples are scoped to pointer gestures, so their cadence follows injected input and is not display FPS. |
| CPU prepare/encode, `queue.submit`, and `paint_texture` call durations | Yes; existing debug diagnostic | CPU wall time spent in these calls. A short `queue.submit` is not evidence that GPU work completed quickly. |
| GPUI profiler `draw_duration` and `present_interval` | Yes, after enabling `gpui/profiler` | `draw_duration` times GPUI's `Window::draw`. `present_interval` is measured between host submission call returns while animation is active. Work and missed-refresh estimates are based on the Wayland frame signal and host submission time. |
| `queue.on_submitted_work_done` callback latency | Yes; same shared queue | Completion notification for previously submitted queue work, but its host timestamp includes event-loop/device-poll delay and any earlier work in that queue. Label this `submit-to-queue-completion-callback`, not GPU execution duration. Keep callbacks short. |
| GPU timestamp queries | Adapter supports them; unavailable on current GPUI device | GPU timestamp deltas can time encoded GPU work, with conversion by `Queue::get_timestamp_period`. wgpu warns that encoder timestamps can be reordered by backend/driver. The GPUI device must request the features before creation; results should be resolved and read asynchronously. |
| Actual compositor presentation timestamp / dropped-presentation feedback | No app-facing API found in the pinned stack | `wl_surface.frame` is the frame-loop pacing signal. The renderer's `queue.present` call returning does not prove that the compositor displayed that buffer. Use a platform `wp_presentation` integration exposed through GPUI, maintain a small platform fork, or instrument externally at the compositor level. |

The viewport is an offscreen texture rendered on GPUI's same device and queue, then sampled by GPUI's own scene renderer. The viewport's CPU `queue.submit` and `paint_texture` timing therefore omit GPUI's later scene-render submission and compositor scheduling. If a queue completion callback is added inside the viewport draw, report exactly which submission it follows and do not interpret it as end-to-end display latency.

## Recommended next measurement slice

Use an opt-in, bounded viewport animation that advances the camera deterministically from elapsed simulation-independent time and calls `request_animation_frame` (or chains `on_next_frame`). Run it without pointer input for a fixed number of seconds at the current 3840×2160 @ 30 Hz mode and fixed client/viewport size. Keep an idle baseline of equal duration. Record:

1. Viewport draw-entry intervals and the existing CPU phase durations.
2. GPUI profiler snapshot deltas, after enabling the optional `profiler` feature; report the fields as host draw/submission and callback-cadence metrics.
3. Optional short `queue.on_submitted_work_done` callbacks, correlated to viewport submit IDs and reported as queue-completion notification latency.
4. Separately record renderer/adapter/backend identity in the running application. A forced standalone Vulkan enumeration confirms this host can enumerate the RTX 3080 through Vulkan, but does not establish which adapter the GPUI instance selects.

This slice is implementable without changing GPUI and removes the synthetic-input pacing confound from the current capture. It can assess host frame-loop cadence and queue completion, but it cannot close a requirement for actual compositor presentation timestamps or GPU execution duration. The former needs a new Wayland presentation-feedback path; the latter needs timestamp-query features enabled when GPUI creates the shared device.

## Source audit

Pinned source locations below are in Cargo's registry source tree (`/home/nick/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/`) for the versions listed above.

- Workbench dependency features omit `profiler`: `prototypes/workbench-ui/Cargo.toml:26-29`. Bite GPUI declares `profiler = ["gpui_authoring/profiler"]`: `bite-gpui-1.25.203/Cargo.toml:75`.
- Animation scheduling API: `bite-gp-authoring-1.25.203/src/window.rs:3030-3053` (`on_next_frame`, `request_animation_frame`).
- Public profiler snapshot and its metric definitions: `bite-gp-authoring-1.25.203/src/window.rs:4051-4087`; `bite-gp-authoring-1.25.203/src/profiler.rs:956-1004`. Its `PresentTiming.present_start/end` are documented as platform submission boundaries, and `record_present_at` uses `present_end` for latency and animation intervals: `bite-gp-authoring-1.25.203/src/profiler.rs:1439-1451,1491-1560`.
- Wayland pacing and private callback: `bite-gp-linux-1.25.203/src/linux/wayland/window.rs:2238-2254` requests `surface.frame` and treats the renderer bool as `PresentationState`; `bite-gp-linux-1.25.203/src/linux/wayland/client.rs:1741-1745` dispatches `wl_callback.done`, and `1749-1779` converts its timestamp. A source search in the pinned Linux platform found `wl_surface.frame` but no `wp_presentation` binding or `wp_presentation_feedback` handler.
- Renderer success semantics: `bite-gp-engine-1.25.203/src/renderer.rs:118-124`; WGPU present path returns true after `queue.present(frame)`: `bite-gp-wgpu-1.25.203/src/wgpu_renderer.rs:1363-1407`.
- Shared WGPU device feature request: `bite-gp-wgpu-1.25.203/src/wgpu_context.rs:541-619` builds the request without timestamp-query features. Same-device sharing is documented in `gpui_interop-0.2.1/src/wgpu_surface.rs:13-31` and implemented by `gpui_interop-0.2.1/src/adapter.rs:59-80`.
- Current viewport submits its offscreen pass, leaves `timestamp_writes: None`, then samples it into GPUI's scene: `prototypes/workbench-ui/src/viewport.rs:1317-1388`. Existing diagnostics explicitly label their samples draw-entry and CPU wall time: `prototypes/workbench-ui/src/viewport.rs:1042-1056`.
- wgpu 30 query and completion APIs: `wgpu-30.0.2/src/api/command_encoder.rs:299-315` (`write_timestamp`, required encoder feature, timestamp ordering caveat); `wgpu-30.0.2/src/api/render_pass.rs:541-551` (in-pass feature); `wgpu-30.0.2/src/api/queue.rs:296-324` (timestamp period and callback/poll behavior).
- Existing 60 Hz capture's own limitations: `docs/ux-evidence/frame-pacing-wayland-60hz/report.md:9-12,40,53`.

The standalone capability probe was run offline against the pinned wgpu 30.0.2 crate. Its successful adapter line was:

```text
adapter name="NVIDIA GeForce RTX 3080" backend=Vulkan device_type=DiscreteGpu vendor=0x10de device=0x2206 timestamp_query=true timestamp_query_inside_encoders=true timestamp_query_inside_passes=true
```

No repository code or GPUI dependency source was edited for this audit.
