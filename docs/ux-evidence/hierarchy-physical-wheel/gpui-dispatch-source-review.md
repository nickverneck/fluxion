# GPUI wheel-dispatch source review

**Date:** 2026-12-04

**Scope:** Independent review of the TestPlatform wheel-dispatch regression in [`main.rs`](../../../prototypes/workbench-ui/src/main.rs), its implementation note, and the prior [physical-scroll source audit](source-review.md). This review does not validate a physical mouse wheel or trackpad.

## Finding

**Implementation blockers: none.** The test points are obtained from the painted bounds of the Design scroll panel, the Properties scroll container, and the viewport input canvas. The event results establish that Design and Properties wheel events change their respective overflowing scroll handles, remain within the discovered negative offset range, and leave the other panel and camera unchanged. The viewport event reaches its parent wheel listener while both panel offsets stay fixed.

At both tested sizes the viewport reports `NoDevice`. The test explicitly checks for that reason and asserts the camera stays unchanged because the existing `viewport_surface_input_allowed` guard returns before `SurfaceInput` processes the event. The test and implementation note do not describe this branch as live viewport zoom. The alternate camera-change assertion only applies when no viewport error exists.

## Source checks

- `sidebar-panel-design` is the `.overflow_y_scroll().track_scroll(&sidebar_scroll)` element. The test uses its painted-bounds center. A successful hierarchy offset change demonstrates that the event reached that scroll region; the unchanged inspector offset, camera, and viewport-parent event count check cross-panel isolation.
- `inspector-scroll` is the exact `.overflow_y_scroll().track_scroll(scroll_handle)` element. Its painted-bounds center is used. The test observes its offset change and confirms that hierarchy offset, camera, and viewport-parent event count remain unchanged.
- `viewport-canvas-input` is attached to the full-size GPU canvas. The test sends the event 16 logical pixels inside its right edge and at its vertical center. The viewport parent's test-only listener count increases by one, while both scroll offsets stay unchanged.
- Offset range assertions use `ScrollHandle::max_offset().y` after the event, require a positive discovered extent, and check `-max_offset - 1 px <= offset <= 0 px`. The 1 px allowance accommodates subpixel layout/scroll rounding. The logs print the measured extents and post-event offsets. The test also has explicit no-overflow branches, although both requested sizes overflow.
- For each event, the test checks relevant camera and cross-panel state. Design and Properties also preserve selection, configuration, project revision/name, Results visibility, result summary, and run status. The viewport branch checks the same state after dispatch.
- The viewport input closure first checks `viewport_surface_input_allowed`; with the observed error it cancels pointer state and returns before the `SurfaceEvent::Scroll` arm calls `apply_viewport_zoom`. The parent wheel listener is separate and increments the test counter, so its receipt alone is not evidence of camera zoom.

## Evidence consistency issue

The earlier [physical-scroll source audit](source-review.md) is now stale in its “Existing tests and gaps” section: lines 37 and 41 say no application GPUI wheel-dispatch test exists and recommend adding one. The new regression closes that application-test gap. Keep the audit's physical-device validation caveat and P2 #8 open, since TestPlatform does not exercise Wayland device/compositor delivery. This documentation issue does not undermine the implementation or test results.

## Validation rerun

Focused regression command:

```sh
cargo +1.97.1 test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support scroll_wheel_events_route_only_to_the_design_properties_or_viewport_target -- --nocapture
```

It passed at 1000×700 and 1256×756. Observed Design max offsets were 168.5 px and 140.5 px; Properties max offsets were 937 px and 729 px. The observed post-event offsets were −64 px and −52 px respectively. Both viewport events reported `GPUI wgpu device unavailable: NoDevice`; camera and panel offsets stayed fixed for that event.

- `cargo +1.97.1 fmt --manifest-path prototypes/workbench-ui/Cargo.toml --check`: passed.
- `cargo +1.97.1 clippy --manifest-path prototypes/workbench-ui/Cargo.toml --all-targets --features gpui-test-support -- -D warnings`: passed.
- `git diff --check`: passed.
