# GPUI element and layout prepaint attribution investigation

**Date:** 2026-12-07
**Dependency set:** Bite GPUI `1.25.203`; its layout engine and Taffy `0.13.0`
**Scope:** Read-only inspection of pinned dependency and Workbench sources. No GUI run or application-source changes were made.

## Decision

The existing foreground journal can name stateful GPUI views, but it cannot name ordinary `div` elements or allocate Taffy's whole-tree layout computation to individual nodes. The built-in debug overlay and element inspector provide frame-time or element identity/bounds information, not per-element CPU timings. GPUI's current profiling annotations do not cover layout or element prepaint, and the default `profiling` backend is a no-op.

Do a bounded, temporary source patch to the pinned `bite-gp-authoring` crate before changing Workbench structure. Add separate timers around root Taffy `compute_layout`, root bounds resolution plus recursive element prepaint traversal, and the remaining window prepaint work. The second bucket necessarily includes lazy pixel-snapped bounds queries made while traversing descendants; label it accordingly rather than calling it pure element prepaint. This will resolve whether the roughly 26 ms phase is mostly layout computation, bounds plus recursive element work, or surrounding window work. Keep the patch out of the product until this measurement shows that repeatable fine-grained attribution is worth maintaining.

An upstream fork is **not justified yet**. For ongoing named subtree timings, the lowest-maintenance public route is to make major groups real stateful child `Render` views and read the existing `ViewTiming` journal. That refactor is not a free wrapper in this Workbench: its panels are currently helper functions sharing `Context<Workbench>` state. It would require deliberate props/callback and state-boundary work. Even after that refactor, Taffy's global layout compute would remain unattributed. If follow-up evidence shows this is a recurring need, propose narrow feature-gated layout scopes upstream or maintain a small patch; do not fork Taffy preemptively.

## What the current result says

The fixed-scene Wayland capture measured whole-window prepaint at a mean of **26.166 ms** at 1000×700 and **26.529 ms** at 1256×756. Its named `Workbench` view self-prepaint averaged **1.54 ms** and **1.60 ms**, respectively. These results localize the time to GPUI work outside the Workbench view's timed prepaint body, but do not prove whether layout computation, recursive element hooks, inspector/deferred work, or hit testing dominates. See the [capture report](workbench-draw-phase-wayland-critic/report.md).

The source explains a material part of this gap:

1. `Window::layout_roots` starts the recorded prepaint interval immediately after root `request_layout`; the interval then includes `stretch_auto_size_to_fill` and `root.prepaint_as_root`, followed by inspector, deferred draws, prompt/drag/tooltip processing, and pointer hit testing (`bite-gp-authoring/src/window.rs`, `layout_roots`).
2. `AnyElement::prepaint_as_root` calls `layout_as_root` before element `prepaint`. `layout_as_root` calls `Window::compute_layout` first (`bite-gp-authoring/src/element.rs`, `prepaint_as_root` and `layout_as_root`).
3. `ViewElement::prepaint` starts its `ViewTiming` clock inside the later element traversal (`bite-gp-authoring/src/view.rs`, `Element for ViewElement`). It therefore does not include that preceding root `compute_layout` call. The reported difference is not necessarily all layout time, because it also includes other work listed above.
4. The default GPUI engine delegates that call to Taffy's `compute_layout_with_measure`, including GPUI's custom measure callbacks for measured nodes (`bite-gp-engine-default/src/layout.rs`, `TaffyLayoutEngine::compute_layout`). GPUI fetches pixel-snapped bounds as elements request them during later traversal. Taffy receives one root compute call; the current journal does not emit per-node duration data.

The phase label “prepaint” is therefore a window-pipeline bucket, not a timer around only element `prepaint` methods.

## API assessment

| Mechanism | What it can attribute | Limitation for this question |
|---|---|---|
| `App::foreground_journal()` and `ForegroundEvent::View` | Request-layout, prepaint, and paint self-time for stateful `Render` entities; nested view time is subtracted. The journal is bounded and can report lost entries. | `ViewTiming` stores a type name, phase, timestamps, and duration, but no element ID or window ID. Only work inside the view callback is timed. Ordinary `div` helpers are not view entities. Views below the 500 µs self-time floor are omitted. |
| GPUI inspector / `ElementId` / source locations | Element identity, hierarchy, style/state inspection, and source location in inspector-enabled/debug configurations. | IDs are labels for inspection and state identity; they do not install timers. `AnyElement::id()` is `None`. The inspector itself also performs prepaint/paint work when open, so it should remain closed for baseline timing. |
| `Div::debug_selector` / `VisualTestContext::debug_bounds` | A selector-to-bounds map for visual tests. | Only recorded for tests or debug builds with `test-support`; otherwise the API is a no-op. It runs in the paint path to record bounds and has no timer or layout-work metric. |
| `Div::on_children_prepainted` | A callback after child prepaint, useful for reading child bounds. | It is a post-children notification, not a start/end hook, and cannot measure time spent in that traversal. |
| Built-in debug frame overlay | Current/percentile/max full `Window::draw` duration and frame count. Its source explicitly bypasses layout and view invalidation. | It has no layout, phase, view, or element breakdown. “Full” means more frame-time summary lines, not a full element profile. |
| `tracing` / `profiling` | An active backend can show scopes where scopes exist; app-authored spans can measure helper construction or callback bodies. | The pinned GPUI code has `profiling::function` on a few outer methods (`Window::draw`, `present`, `dispatch_event`), but no tracing spans around `layout_roots`, `compute_layout`, Taffy, or each element. The default `profiling` crate feature set uses its empty backend. App-level spans around helpers would mostly measure tree construction in Workbench request-layout, not Taffy's later prepaint/layout pass. |

The Workbench currently has a single `impl Render for Workbench`; the major regions are ordinary functions returning `AnyElement` or `Div` rather than independent stateful views. Its diagnostics already consume the public foreground journal and retain `Draw` phase samples plus `View` self-time rows. There is no missing public journal query that can recover element timings after the fact.

## Recommended next measurement

Use a short-lived, local Cargo patch against the exact pinned `bite-gp-authoring 1.25.203` source. Add feature-gated `Instant` brackets in the existing frame path for:

1. `Window::compute_layout`, which delegates to Taffy's root `compute_layout_with_measure` and includes GPUI measure callbacks. Do not label this timer as the GPUI bounds pass.
2. The root bounds request immediately after compute together with recursive element traversal. Descendant pixel-snapped bounds resolve lazily during that traversal, before each element's hook, so this bucket is **bounds plus recursive prepaint**, not pure element-prepaint time.
3. `stretch_auto_size_to_fill` and the remaining window work (inspector, deferred roots, prompt/drag/tooltip, hit-test) as separate or combined remainder buckets.

Keep the same fixed scene, client sizes, build profile, closed inspector, hidden GPUI debug frame overlay, and bounded redraw count as the prior capture. Record at least the per-run sample count, median, p95, and max; preserve the existing whole-window prepaint sample alongside the new buckets. Emit only after the sample window ends. Compare the instrumented result to the current baseline and repeat the capture if timers materially move the totals. This is diagnostic wall time, not a claim about release performance.

If root `compute_layout` dominates, next test one layout-heavy region at a time with a controlled A/B scene omission and fixed viewport bounds. That gives marginal-work evidence, not exact per-node cost: removing a subtree changes flex/grid inputs and cache invalidation. If recursive prepaint dominates, named stateful child views can provide useful major-group `ViewTiming` rows without timing every `div`; compare their self-time totals with the root phase and keep unassigned time visible. Do not sum inclusive nested view intervals as if they were disjoint.

This first split needs only a tiny temporary patch around existing calls, not a permanent GPUI fork. The timers add a handful of clock reads per frame and no per-node allocations, so their overhead should be small relative to a 26 ms phase, but verify it with paired runs. Timings remain susceptible to scheduler, cache, and thermal variation even with a deterministic scene. Avoid instrumenting every element: a timer and journal event per node can perturb traversal substantially and produce noisy, high-cardinality output.

## What cannot be answered with current public APIs

- CPU duration for a named ordinary `div`/helper subtree's `request_layout`, Taffy layout contribution, or `prepaint` traversal.
- Per-Taffy-node compute duration or a defensible allocation of the one root layout call to panels/elements.
- Whether this phase's remaining time is inside individual element hooks versus all surrounding `Window::layout_roots` work.

View-level timing can answer part of the major-group question only after major groups become stateful GPUI views. `ElementId`, inspector source locations, bounds selectors, and child-prepaint callbacks do not fill these gaps.

## Fork decision and maintenance boundary

Use a temporary local patch for the proposed phase split and discard it after collecting the evidence. Do not carry a GPUI fork only to obtain this one measurement. If recurring production diagnostics require named layout/prepaint scopes, first discuss upstream API support: a feature-gated timing hook around compute-layout and stable named subtree scopes, with a documented sampling/overhead budget. A local fork is a fallback only if upstream cannot support that need and the resulting data drives ongoing optimization. Per-node Taffy profiling would be a separate, higher-maintenance proposal.

### Source references

- Pinned Workbench dependency versions: `prototypes/workbench-ui/Cargo.toml`, `prototypes/workbench-ui/Cargo.lock` (`bite-gp-authoring`, `bite-gp-engine-default`, `taffy`).
- Existing measurement and interpretation: `docs/ux-evidence/workbench-draw-phase-wayland-critic/report.md`.
- GPUI phase boundary: `bite-gp-authoring-1.25.203/src/window.rs`, `Window::layout_roots` and `Window::paint_roots`.
- Root layout before prepaint: `bite-gp-authoring-1.25.203/src/element.rs`, `AnyElement::layout_as_root` and `AnyElement::prepaint_as_root`.
- View timers: `bite-gp-authoring-1.25.203/src/view.rs`, stateful `ViewElement` path; `bite-gp-authoring-1.25.203/src/profiler.rs`, `ViewTiming`, `VIEW_TIMING_FLOOR`, `WindowProfiler::end_view`.
- Layout engine and Taffy: `bite-gp-engine-1.25.203/src/frame_session.rs`; `bite-gp-engine-default-1.25.203/src/layout.rs`; Taffy `0.13.0`.
- Bounds and overlay behavior: `bite-gp-authoring-1.25.203/src/elements/div.rs`, `debug_selector` and `on_children_prepainted`; `bite-gp-authoring-1.25.203/src/debug_overlay.rs`.
