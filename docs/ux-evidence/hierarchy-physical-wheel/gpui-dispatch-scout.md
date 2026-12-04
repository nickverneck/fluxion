# GPUI scroll-event testability scout

**Date:** 2026-12-04
**Scope:** Read-only source audit; no GUI input or files were changed during the scout.

## Finding

The pinned Bite GPUI test harness can dispatch a `ScrollWheelEvent` at a chosen window coordinate and inspect the workbench's panel offsets and camera state. This supports an application-level event-routing regression without physical wheel input.

`prototypes/workbench-ui/Cargo.toml` pins Bite GPUI 1.25.203 and enables the optional `gpui-test-support` feature. `VisualTestContext::simulate_event<E: InputEvent>` sends a typed event through `TestPlatform` after drawing. GPUI's own list tests construct scroll events the same way:

```rust
visual.simulate_event(gpui::ScrollWheelEvent {
    position: point(px(x), px(y)),
    delta: gpui::ScrollDelta::Pixels(point(px(0.0), px(-48.0))),
    ..Default::default()
});
```

Pixel deltas exercise precision-scroll routing; `ScrollDelta::Lines` can model wheel-style deltas. Event position is in window pixels.

The test can inspect `hierarchy_scroll` and `inspector_scroll` offsets/max offsets and compare the `CameraState` held by the workbench. The hierarchy and viewport have usable debug/layout bounds. Properties has no debug selector on the scroll container yet, so a focused test needs either a stable child coordinate or a selector added to that container.

## Proposed regression

At 1000×700 and 1256×756, draw once to establish hit tests and find known points inside the hierarchy, Properties, and viewport. For each event, compare all three state domains:

- Over overflowing Design hierarchy content, hierarchy offset should move within its range while inspector offset and camera stay unchanged.
- Over overflowing Properties content, inspector offset should move while hierarchy offset and camera stay unchanged.
- Over the viewport, camera zoom should change while both panel offsets stay unchanged.
- If a panel does not overflow at a given size, verify its offset and camera remain unchanged; that case cannot prove visible panel movement.

Use both a pixel delta and a line delta if the pinned test API supports them consistently. Keep the live real-device check open: this regression does not establish that Wayland delivers physical mouse-wheel or precision-trackpad events with correct position, phase, momentum, and delta.

## Source references

- Workbench test support and state: `prototypes/workbench-ui/src/main.rs` (`VisualTestContext`, `hierarchy_scroll`, `inspector_scroll`, and `camera`).
- GPUI dependency pin: `prototypes/workbench-ui/Cargo.toml`.
- Existing physical-input limitation: [hierarchy source review](source-review.md).
