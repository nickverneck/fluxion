# UI and 3D viewport feasibility

**Status:** Direct wgpu selected for the viewport prototype; GPUI distribution and production integration remain open.

## Decision

Use **direct wgpu** as the initial viewport renderer. Defer Bevy as an optional future experiment; do not make the simulation depend on either renderer. This chooses the rendering approach for the next workbench slice, not the GPUI distribution or a production packaging stack.

The choice follows the tested same-device route and the viewport's expected needs: CAD geometry, scientific vectors and scalar fields, and custom overlays. Direct wgpu avoids adding Bevy's ECS, PBR assets, and render graph while the scene is small and purpose-built. Bevy successfully rendered an offscreen scene through the same GPUI-owned wgpu device, so it remains technically possible if its higher-level scene features later justify the extra integration surface.

The implementation remains an isolated prototype using Bite GPUI. At the pinned `bite-gpui` 1.25.203 source revision, the crate manifest declares Apache-2.0, matching the published crate archive's manifest, `LICENSE-APACHE`, and `NOTICE`; the source repository itself is mixed-license and its root also carries GPL-3.0-or-later code. This narrows the previous package/repository metadata discrepancy, but does not establish the license scope of every archived source file or approve distribution. Keep a source-scope and release license review open. The direct-wgpu same-device bridge finding remains unchanged. Upstream Zed GPUI custom-renderer discussions are proposals, not a production API; see the [custom pass discussion](https://github.com/zed-industries/zed/discussions/66371), [external compositor proposal](https://github.com/zed-industries/zed/discussions/60572), and the [updated distribution research](../gpui-distribution-research.md).

## Evidence

The runnable prototype in [prototypes/ui-feasibility](../../prototypes/ui-feasibility/README.md) uses Bite GPUI 1.25.203, `gpui_interop` 0.2.1, Bevy 0.20.1, and wgpu 30.0.2. Both the Bevy and direct-wgpu examples checked and built. The Bevy example ran under X11/Vulkan on an RTX 3080. It shared the GPUI window device and composited a Bevy offscreen texture without a CPU readback. The measured texture composition was approximately 0.03–0.05 ms/frame; the full window cadence was approximately 28–29 fps, limited or at least affected by an observed 33 ms X11 refresh interval.

This validates a same-device integration route for the Bite distribution. A later Hyprland 0.57.2 check also launched the workbench as a native Wayland surface (`xwayland=false`) and verified the viewport redraw at 1600×1000 and 1000×700 plus keyboard activation of a camera snap; see the [Wayland UX report](../ux-review-workbench-wayland-round1.md). It does **not** validate upstream Zed GPUI 0.2.2, high-DPI transitions, continuous resize, manual pointer interaction under Wayland, object picking, or a 60 fps target. The prototype's Bevy depth buffer is private to its 3D render graph and is not shared with GPUI controls.

Upstream Zed GPUI's November 2026 discussion presents the custom GPU pass for its wgpu renderer as a sketch, and a separate external-compositor proposal is still a proposal rather than a supported public API. The small GPUI patch described in the Metal example is feasible in size, but cross-platform maintenance and lifecycle behavior still need proof. See the [custom GPU pass discussion](https://github.com/zed-industries/zed/discussions/66371) and the [external compositor proposal](https://github.com/zed-industries/zed/discussions/60572).

## Implementation direction

Keep the simulation independent of UI and rendering crates. The workbench prototype is proceeding with **direct wgpu**. The demonstrated direct-wgpu path is thinner than the Bevy path for CAD geometry, field arrows, scalar fields, picking, and custom overlays. Keep Bevy deferred unless its ECS, asset pipeline, or PBR renderer later removes enough work to justify its larger dependency and render-graph surface.

Do not add Bite GPUI or `gpui_interop` to the main workspace yet. Their live integration is useful evidence, but Bite is a separate distribution from Zed GPUI. The pinned package and the source repository have different license scopes: the GPUI package declares Apache-2.0 while the multi-crate repository contains GPL-3.0 and Apache-2.0 material. A target-filtered normal-dependency metadata inventory is recorded in the [distribution research](../gpui-distribution-research.md); it does not replace file-level provenance or release-license review. Maintenance and support policy still need review. Native Wayland now has a basic runtime smoke check, while high-DPI behavior, broader Wayland interaction, and display pacing remain unverified. If upstream GPUI needs a small renderer extension, prototype and track that patch separately. If the custom-renderer seam becomes expensive to maintain, evaluate egui + wgpu as the fallback.

Bevy's normal standalone window/event-loop ownership is not suitable for an embedded workstation viewport. The prototype avoids that conflict by letting GPUI own the window and passing its device/queue to Bevy's manual renderer. This preserves a single window and avoids a second device, but it does not merge UI and 3D depth buffers.

## Gates before renderer adoption

1. Select and pin the actual GPUI distribution/revision; audit all package licenses, maintenance activity, API stability, and native system dependencies.
2. Extend the existing X11 and native-Wayland smoke checks with two display scales, broader Wayland pointer/input coverage, orbit/pan/zoom, and object picking.
3. Inspect depth behavior and verify 3D picking against known geometry. If overlays need shared depth, prove a supported mechanism or keep overlays in the viewport renderer.
4. Measure the 60 fps target separately from host refresh/presentation pacing on the RTX 3080-class system and one lower-capability adapter.
5. Confirm the integration can be built and tested without adding a UI dependency to `electrocad-simulation`.

The remaining interaction and user-workflow tasks are listed in [the UX review](../ux-review.md).
