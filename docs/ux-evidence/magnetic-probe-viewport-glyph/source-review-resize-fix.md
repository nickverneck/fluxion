# Magnetic probe viewport glyph resize-fix source review

## Review result

**Pass for the source-level resize fix.** B1 from the [first review](source-review.md) is resolved for settled frames: a changed canvas bounds value is stored before a deferred weak-entity notification, so the next Workbench render recalculates both the accessible status and the glyph input using the new bounds. Equal bounds do not notify again. I found no new physics, transform, rendering-capacity, picking, or data-mutation blocker in this follow-up.

There is one transitional paint after a resize in which the callback may still draw the glyph captured from the prior render. The deferred notification repairs the next render; it does not make the current callback recalculate the status from its just-observed bounds. This is the expected one-frame handoff of the implemented notification design. The follow-up regression checks the settled wide → compact → wide results; native Wayland review should inspect after the resize settles and may also note any visible transient.

## Resize synchronization

`gpu_canvas` invokes its callback at paint time (GPUI source: `bite-gp-authoring-1.25.203/src/elements/gpu_canvas.rs:16,119`). The callback observes the current canvas bounds, stores them in the shared `Cell`, then queues `App::defer` with a `WeakEntity<Workbench>` update and `cx.notify()` ([main.rs:18107](../../../prototypes/workbench-ui/src/main.rs:18107), [main.rs:18115](../../../prototypes/workbench-ui/src/main.rs:18115), [main.rs:18117](../../../prototypes/workbench-ui/src/main.rs:18117)). GPUI defines `App::defer` to run at the end of the current effect cycle (`bite-gp-authoring-1.25.203/src/app.rs:2278`); `WeakEntity::update` is conditional on the entity still existing (`bite-gp-authoring-1.25.203/src/app/entity_map.rs:799`). This avoids synchronously notifying the Workbench from the paint callback and safely drops the refresh if the Workbench has been released.

Because the bounds `Cell` is updated before the deferred closure is enqueued, the next Workbench render reads the newest value when it rebuilds `MagneticProbeViewportStatus` ([main.rs:9520](../../../prototypes/workbench-ui/src/main.rs:9520), [main.rs:9525](../../../prototypes/workbench-ui/src/main.rs:9525)). That render passes the recomputed status into the canvas closure ([main.rs:9547](../../../prototypes/workbench-ui/src/main.rs:9547)). The observed bounds include origin and size, so layout movement as well as width/height changes trigger a refresh.

`observe_viewport_canvas_bounds` returns false when the complete bounds value is unchanged and true only after storing changed bounds ([main.rs:1201](../../../prototypes/workbench-ui/src/main.rs:1201), [main.rs:1205](../../../prototypes/workbench-ui/src/main.rs:1205)). Stable paints therefore do not schedule further notifications. The initial paint schedules one refresh from `None` to the first observed bounds, then reaches the stable path. Resize oscillation can enqueue one refresh per distinct observed value, which is appropriate while size is changing.

The stale glyph captured by the callback is still used for the paint that discovers the resize ([main.rs:18102](../../../prototypes/workbench-ui/src/main.rs:18102), [main.rs:18155](../../../prototypes/workbench-ui/src/main.rs:18155)). This permits a single interim draw with old framing. After the deferred notification, status calculation uses the updated bounds, and subsequent paints use that status. No persistent disagreement remains for settled canvas sizes.

## Regression strength and validation

The new regression uses the review fixture and pan and exercises the prior wide/compact edge case. It checks Wide `ready`, stable Wide, Compact `outside-framing`, stable Compact, then Wide `ready`; the bounds observer only increments its notification counter on changes ([main.rs:1239](../../../prototypes/workbench-ui/src/main.rs:1239), [main.rs:1254](../../../prototypes/workbench-ui/src/main.rs:1254), [main.rs:1273](../../../prototypes/workbench-ui/src/main.rs:1273)). This is a focused unit regression of changed-bounds gating and status recomputation. Its `deferred_notifications_scheduled` counter models the callback branch; the test does not instantiate GPUI's actual deferred effect queue or assert an accessibility-tree transition after resize. I verified the actual callback-to-defer-to-notify wiring by source inspection.

One render detail remains: status/frustum calculation uses logical `CanvasBounds` aspect ([viewport.rs:1634](../../../prototypes/workbench-ui/src/viewport.rs:1634)), while the draw uses rounded backing-pixel width and height ([main.rs:18121](../../../prototypes/workbench-ui/src/main.rs:18121), [viewport.rs:1139](../../../prototypes/workbench-ui/src/viewport.rs:1139)). Uniform scale preserves aspect before rounding; any discrepancy is limited to backing-pixel rounding. The native review remains necessary for the requested compact/wide visual placement, accessibility, and picking checks.

Focused checks run for this review:

- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml changed_canvas_bounds_schedule_one_refresh_and_recompute_probe_framing -- --nocapture`: **1 passed**.
- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml magnetic_probe_ -- --nocapture`: **14 passed**.
- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support viewport_magnetic_probe_gate_is_accessible_and_view_only -- --nocapture`: **1 passed**.

No source, backlog, or implementation-report files were edited for this review; this review file is the only artifact created.
