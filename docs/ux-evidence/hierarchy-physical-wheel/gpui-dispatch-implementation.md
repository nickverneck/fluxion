# GPUI scroll-wheel dispatch regression

**Date:** 2026-12-04

**Scope:** TestPlatform event-routing regression for the Design hierarchy, Properties inspector, and viewport. This is not physical mouse-wheel or trackpad validation.

## Result

The regression dispatches `ScrollWheelEvent` at the center of each scroll viewport and at a clear point inside the viewport canvas. At both originally requested sizes, the hierarchy and Properties inspector overflow and their events change only their own scroll offsets. Additional full-layout cases measure the height transition: Design still overflows by 27.5 px at 1256×1000, while at 1256×1100 its max offset is zero and a Design wheel event leaves it at zero. The test uses the unmodified Workbench content at every size; the no-overflow branch is exercised at 1256×1100.

| Window size | Design max offset | Design offset after wheel | Properties max offset | Properties offset after wheel |
| --- | ---: | ---: | ---: | ---: |
| 1000×700 | 168.5 px | −64 px | 937 px | −52 px |
| 1256×756 | 140.5 px | −64 px | 729 px | −52 px |
| 1256×1000 | 27.5 px | −27.5 px | 485 px | −52 px |
| 1256×1100 | 0 px | 0 px | 385 px | −52 px |

The Design event uses a −64 px pixel delta. The Properties event uses a −2 line delta. At 1256×1100 the no-overflow assertion allows at most 1 logical pixel of max-offset residue for GPUI layout rounding, checks the initial hierarchy offset is within the same zero tolerance, and verifies the wheel leaves it exactly unchanged. After each Design or Properties event, the other panel offset and camera are unchanged. Selection, model configuration, project revision/name, Results visibility, result summary, and result status also remain unchanged.

**Viewport branch: parent dispatch / no cross-scroll; SurfaceInput disabled.** The viewport event uses a −48 px pixel delta. The TestPlatform canvas reports `GPUI wgpu device unavailable: NoDevice` at all four sizes. The event reaches the viewport parent's wheel listener, while the existing unavailable-viewport guard suppresses the `SurfaceInput` callback and keeps the camera unchanged. Both panel offsets remain unchanged. The test therefore records correct event targeting and safe unavailable-device behavior; it does not claim that TestPlatform changed the camera through the GPU surface path.

Prior live native Wayland reports separately recorded viewport wheel zoom at 1000×700 and at both requested sizes ([camera controls, round 3](../../ux-review-workbench-wayland-round3-camera-controls.md), [dense route review](../selected-route-marker-zoom/dense-crossing-wayland.md)). Those checks do not establish the Design hierarchy's physical wheel routing, which remains open.

## Event points

All positions below are GPUI window-logical pixels. Design and Properties use the centers of their painted scroll viewports. The viewport point is 16 px inside the canvas's right edge, at its vertical center, away from the compact view gizmo.

| Window size | Design | Properties | Viewport canvas |
| --- | --- | --- | --- |
| 1000×700 | (88, 434.75) | (889, 286.25) | (761, 289.25) |
| 1256×756 | (123, 451) | (1105, 312.25) | (939, 315.25) |
| 1256×1000 | (123, 631.5) | (1105, 434.25) | (939, 437.25) |
| 1256×1100 | (123, 681.5) | (1105, 484.25) | (939, 487.25) |

The test primes the pointer at each event point before dispatch. A temporary routing probe confirmed the viewport canvas and parent receive the viewport `ScrollWheelEvent`; that probe was removed. A test-only parent-listener counter remains so the regression can assert that sidebar events do not bubble to the viewport and that the viewport event does reach its parent.

## Validation limits

The pinned TestPlatform has no wgpu device in this environment, so its viewport error guard prevents camera zoom events from reaching the viewport `SurfaceInput` callback. The conditional test expects a camera change if the test platform has a usable device; with `NoDevice`, it asserts the event reached the viewport parent, both panels stayed fixed, and the camera stayed unchanged under the guard.

No physical Wayland mouse-wheel or precision-trackpad event was tested here. This regression does not establish device delta, phase, momentum, or compositor delivery. Parent P2 #8 remains open for physical-input validation.

## Commands

Focused regression:

```sh
cargo +1.97.1 test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support scroll_wheel_events_route_only_to_the_design_properties_or_viewport_target -- --nocapture
```

The focused test passed at all four sizes with the offsets above.

Full validation also passed:

```sh
cargo +1.97.1 test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support
cargo +1.97.1 clippy --manifest-path prototypes/workbench-ui/Cargo.toml --all-targets --features gpui-test-support -- -D warnings
cargo +1.97.1 build --manifest-path prototypes/workbench-ui/Cargo.toml
cargo +1.97.1 fmt --manifest-path prototypes/workbench-ui/Cargo.toml --check
git diff --check
```

The full UI test suite passed (304 tests); strict Clippy, the ordinary build, formatting check, and diff check also passed.
