# Hierarchy wheel routing source review

**Scope:** source-only review for P2 #8. No real mouse or trackpad event was available to this review, so this is not a physical-input validation result.

## Finding

No source-level route from the Design hierarchy to viewport zoom was found. The Design content panel has its own vertical overflow scroll and tracked `hierarchy_scroll` handle. Its scroll-wheel listener stops propagation. The viewport has a separate `SurfaceInput` wheel handler that applies zoom only when the pointer hit-tests onto that surface. GPUI dispatches scroll callbacks only for hitboxes eligible to handle scrolling; the surface is not eligible when the pointer is over the sidebar.

The source therefore supports the intended behavior: wheel/trackpad input over scrollable Design content changes the hierarchy offset, and it should not zoom the viewport. If the hierarchy has no overflow at the tested window size, its offset stays put while the event is still stopped at the panel. A real device check is still required to establish that Linux/Wayland delivers wheel and precision trackpad events as expected and that the user-visible behavior matches this source path.

## Application paths

- [`main.rs:6503–6525`](../../../prototypes/workbench-ui/src/main.rs) chooses `hierarchy_scroll` for the Design tab and attaches it to `sidebar_content_panel` with `.overflow_y_scroll().track_scroll(...)`. The same panel has `.on_scroll_wheel(... cx.stop_propagation())`, followed by the hierarchy/tree content. The Library tab uses a different handle in the same panel.
- [`main.rs:4392–4404`](../../../prototypes/workbench-ui/src/main.rs) is the dedicated hierarchy-step handler. It clamps a 64 px step to the scroll limits, updates only `hierarchy_scroll`, and notifies the UI.
- [`main.rs:6404–6439`](../../../prototypes/workbench-ui/src/main.rs) builds the Up/Down shortcuts using the hierarchy handle's current offset and limit.
- [`main.rs:15501–15537`](../../../prototypes/workbench-ui/src/main.rs) defines those 24×24 px buttons. Their action calls only `scroll_hierarchy_by`; their accessible description says they do not change selection or viewport camera.
- [`main.rs:11080–11110`](../../../prototypes/workbench-ui/src/main.rs) builds the Properties inspector. [`main.rs:13036–13090`](../../../prototypes/workbench-ui/src/main.rs) contains the shared `side_panel` builder: inspector content has its own overflow scroll, handle, and propagation stop at lines 13079–13088. [`main.rs:14470–14478`](../../../prototypes/workbench-ui/src/main.rs) gives Results its own overflow scroll and propagation stop. These panels do not share the viewport camera handler.
- [`main.rs:13254–13333`](../../../prototypes/workbench-ui/src/main.rs) maps `SurfaceEvent::Scroll` on the wgpu canvas to `apply_viewport_zoom`. [`main.rs:13406–13414`](../../../prototypes/workbench-ui/src/main.rs) attaches a parent wheel listener only to flush the camera's pending UI update after the canvas handler runs.
- The pinned `gpui_interop-0.2.1` `src/input.rs:404–420` converts a GPUI scroll event into a surface-local `SurfaceEvent::Scroll`. It does not globally forward the event to other surfaces.

## GPUI event-order check

The workbench pins Bite GPUI 1.25.203 in [`Cargo.toml:20`](../../../prototypes/workbench-ui/Cargo.toml). I checked its source under `~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/bite-gp-authoring-1.25.203/`. In that version:

1. `Div::paint` registers each element's custom mouse listeners and then its overflow scroll listener (`bite-gp-authoring-1.25.203/src/elements/div.rs:2637–2644`).
2. `.on_scroll_wheel` registers a bubble-phase callback guarded by `hitbox.should_handle_scroll(window)` (`.../elements/div.rs:1075–1084`, with the listener wrapper at `2875–2880`).
3. The overflow handler is also bubble-phase and guarded by the same hitbox predicate (`.../elements/div.rs:3373–3392`). It is appended after custom handlers. Mouse listeners bubble in reverse registration order (`.../window.rs:6657–6677`), so the panel's native overflow scroll is processed before its custom propagation stop. The stop therefore blocks later ancestors without suppressing the panel's own scroll.
4. `Hitbox::should_handle_scroll` checks membership in the current scroll hit-test (`.../window.rs:835–842`); GPUI documents it as the predicate for locating the outer scroll container (`.../window.rs:933–940`). This is the routing boundary that should keep an unrelated viewport surface from receiving a sidebar scroll.

The explicit stop in the sidebar is useful defense in depth for future ancestors. The viewport is currently a sibling region in the workbench layout, so ordinary pointer hit-testing already sends the wheel to only the region under the cursor.

## Existing tests and gaps

- [`main.rs:15882–15931`](../../../prototypes/workbench-ui/src/main.rs) tests the dedicated hierarchy controls: 64 px movement, clamping at the lower edge, normalization of stale offsets, and a zero-overflow no-op.
- [`main.rs:16128–16141`](../../../prototypes/workbench-ui/src/main.rs) tests the controls' accessible names, 24 px size, and exclusion from the tab order.
- [`main.rs:15935–15983`](../../../prototypes/workbench-ui/src/main.rs) covers bounded Properties-control offsets.
- At the time of this source-only audit there was no application test dispatching a GPUI `ScrollWheelEvent` at hierarchy coordinates. The gap is now closed by the [GPUI dispatch regression](gpui-dispatch-implementation.md) and its [independent source review](gpui-dispatch-source-review.md): at both requested sizes the Design and Properties offsets move independently and the other panel/camera remain unchanged. TestPlatform reports `NoDevice` for the viewport, so its wheel event is checked for parent delivery and no cross-scroll under the unavailable-viewport guard; the test does not claim camera zoom.

## Recommendation

Keep P2 #8 open until a physical mouse wheel and, if available, a precision trackpad are tried over Design content at both 1000×700 and 1256×756. The GPUI dispatch regression now provides repeatable application-level coverage for hierarchy, Properties, and viewport hit-testing; see [its implementation report](gpui-dispatch-implementation.md) and [independent review](gpui-dispatch-source-review.md). Record whether hierarchy content overflows at each physical window size; when it does, confirm its rows move while the camera pose stays fixed. Also try scrolling over Properties and over the viewport as controls: Properties should scroll only itself, while the viewport should zoom. Physical Wayland device delivery remains unverified.
