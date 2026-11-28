# GPUI viewport feasibility prototype

This is an isolated recipe for reproducing the Linux GPUI + Bevy and GPUI + wgpu viewport examples. It is deliberately outside the Cargo workspace. The prototype source is fetched at a pinned commit by [`repro.sh`](repro.sh); the script adapts that commit to exact published package versions and current input-event variants before building.

## Reproduce

Install the Rustup toolchain 1.97.1, a Linux graphics driver, and the native dependencies required by [Bite GPUI](https://github.com/bite-gpui/bite-gpui). The pinned Bevy 0.20.1 dependency graph includes `wesl`, which requires Rust 1.97.1. The sample opens a window, so a graphical X11 or Wayland session is required to run it.

From the repository root:

```sh
prototypes/ui-feasibility/repro.sh --check
prototypes/ui-feasibility/repro.sh --build
prototypes/ui-feasibility/repro.sh --run-bevy
```

The script prints the temporary checkout path. The two run modes open the interactive examples and keep the process alive until closed or interrupted:

```sh
prototypes/ui-feasibility/repro.sh --run-wgpu
prototypes/ui-feasibility/repro.sh --run-bevy
```

It builds the upstream prototype at `bb8592593cc2255dc3f5da76aa4437193f27c9ee`, with published Bite GPUI packages pinned to `1.25.203`, `gpui_interop` source from that commit (`0.2.1`), Bevy `0.20.1`, and wgpu `30.0.2`. The checkout itself is not the Zed project's upstream GPUI distribution: Bite GPUI is a separate distribution/fork.

The script makes three compatibility edits in the temporary checkout:

1. Replaces sibling `bite-gpui` path dependencies with exact published Bite package versions.
2. Pins the Bevy and wgpu versions selected by the successful build.
3. Ignores `PointerEnter`, `PointerLeave`, and `Scroll` in each example's input match, because the pinned demo commit predates those variants in `gpui_interop` 0.2.1.

No source or manifest inside the ElectroCAD Cargo workspace is changed by the recipe. Use a custom empty scratch directory by setting `ELECTROCAD_FEASIBILITY_DIR`; by default it creates a new directory under `$TMPDIR`.

## What the prototype does

The Bevy example disables Bevy's own window/event-loop backend and lets GPUI own the application window and frame cadence. During GPUI painting, it obtains the GPUI window's wgpu device and queue through the Bite `gpu_canvas`/`gpui_interop` APIs, gives those resources to Bevy with `RenderCreation::Manual`, and lets Bevy's render graph draw a 3D PBR scene into an offscreen texture. GPUI samples that texture view on the same device. The normal path does not read pixels back to the CPU, export a dma-buf, or create a second GPU device.

The sibling wgpu example builds a scene directly with wgpu. It uses the same GPUI window and same-device texture path. The examples include pointer drag and scroll handling in source; the live run below did not include manual input, resize, or DPI interaction tests.

## Run results

Results from this feasibility pass:

- `cargo check -p interop_bevy -p interop_wgpu` succeeded with the script's pinned versions and compatibility edits.
- `cargo build -p interop_bevy -p interop_wgpu` succeeded.
- The Bevy window ran for 15 seconds on Linux X11 (`DISPLAY=:0`, no `WAYLAND_DISPLAY`) using an NVIDIA RTX 3080 with the Vulkan backend. Logs identified the GPUI/Bevy shared device and equal GPUI/Bevy tick counts.
- During that run, Bevy's reported update was about 1.8–2.0 ms/frame, GPU wait about 0.3–0.4 ms, texture composition about 0.03–0.05 ms, and the full window cadence about 28 fps. GPUI's X11 loop reported a 33 ms refresh interval. This run did not reach or validate the 60 fps target.
- Mesa EGL emitted warnings while the app selected the NVIDIA Vulkan device. The warnings did not stop the window from rendering.
- A separate `cargo check` of the published `gpui_interop 0.2.1` `interop_cube_drag` example also succeeded. That is a direct Vulkan-to-GPUI surface example and is separate from the Bevy live run.

The Bevy sample uses a 3D PBR camera and Bevy's own depth-tested render graph. That exercised Bevy's internal 3D depth path, but depth values were not inspected and GPUI's UI layers do not share Bevy's depth buffer. The 3D pointer handling and scroll code compiled, but were not manually exercised. Resize, object selection/picking, multi-monitor/high-DPI transitions, and Wayland were not exercised.

The pinned demo workspace and current GPUI core have drifted. A first build against the current `bite-gpui` main checkout failed on renamed/missing APIs; the published `1.25.203` package set compiled after adapting the demo's newer `SurfaceEvent` variants. Treat the integration crate as provisional and pin it; do not assume that a GPUI API from this fork is available unchanged in upstream Zed GPUI.

## Finding

The renderer bridge is technically feasible. A separate Bevy window is the wrong ownership model for this application: Bevy's `WinitPlugin` owns a window and replaces the Bevy app runner with a winit event loop. For an integrated workstation, GPUI should own the window and input loop; a Bevy app can run headlessly and target an offscreen texture instead.

For the first ElectroCAD viewport, prefer GPUI plus direct wgpu once the upstream GPUI rendering hook is settled. This keeps the renderer's work explicit, uses the same-device texture path, and avoids Bevy's ECS, asset, PBR, and render-graph costs when the initial scene mainly needs CAD geometry, scientific vectors, scalar fields, and custom overlays. Keep Bevy as an optional prototype if its PBR scene, asset pipeline, or ECS materially reduces later engineering work. The live run proves feasibility, not that Bevy is necessary or that the complete viewport requirements are met.

If maintaining a GPUI renderer extension proves too costly, egui+wGPU is a credible fallback: `egui-wgpu` has a documented custom render callback with access to wgpu command encoding and a demo that draws 3D content inside egui. This still needs separate verification for our depth, picking, DPI, and Wayland requirements.

## Constraints to resolve before choosing a UI renderer

- Upstream Zed GPUI is pre-1.0 and changes often. Its current repository has a wgpu renderer crate on Linux, but the public custom-GPU-pass/surface API is still discussed in [issue #66371](https://github.com/zed-industries/zed/discussions/66371). A separate [external-compositor proposal](https://github.com/zed-industries/zed/discussions/60572) shows a branch experiment; neither should be treated as a supported upstream API without checking its merge status.
- Same-device texture sharing is the cleanest path. Bevy PBR can need more storage-buffer/uniform limits and texture-format features than a small hand-written wgpu renderer. Query adapter limits/features and configure GPUI's device before enabling PBR; report a clear unsupported-device mode.
- GPUI and Bevy have separate render graphs. Bevy can use its own color/depth passes; UI overlay order comes from GPUI compositing. A 3D object cannot occlude an ordinary GPUI control using a shared depth buffer.
- GPUI pointer events need to be translated to the viewport's physical-pixel coordinates. Bevy ray casting or an ID buffer can implement 3D picking, but the prototype does not wire that up.
- A resizable scientific viewport must recreate/resize its color and depth targets from the element's physical bounds and display scale. The prototype's source has a resize path, but it was not tested here under Wayland or high-DPI changes.
- The external transfer route adds platform-specific handles and fences. The published interop crate documents Linux dma-buf and Windows shared-texture routes; it does not provide the same path on macOS. On macOS GPUI uses Metal, so a wgpu viewport needs a Metal texture bridge/fork or a different renderer path.

## References

- [Bite GPUI interop prototype and source](https://github.com/bite-gpui/gpui_interop)
- [`gpui_interop` 0.2.1 API docs](https://docs.rs/gpui_interop/0.2.1/gpui_interop/)
- [Bevy 0.20.1 `RenderCreation`](https://docs.rs/bevy/0.20.1/bevy/render/settings/enum.RenderCreation.html)
- [Bevy 0.20.1 `WinitPlugin`](https://docs.rs/bevy/0.20.1/bevy/winit/struct.WinitPlugin.html)
- [Upstream Zed GPUI README](https://github.com/zed-industries/zed/blob/main/crates/gpui/README.md)
- [Upstream Zed Linux GPUI renderer crate](https://github.com/zed-industries/zed/tree/main/crates/gpui_wgpu)
- [egui-wgpu custom 3D callback example](https://github.com/emilk/egui/blob/main/crates/egui_demo_app/src/apps/custom3d_wgpu.rs)
