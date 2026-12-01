# Dense route readability follow-up

## Scope

Reviewed the four committed native Wayland captures for the 70-point Outbound route at 1000×700 and 1256×756, camera distance 0.25 and 3.0. Also inspected the route-point inspector, `Focus point` behavior, camera tests, and existing source review. This is a read-only assessment; the fixture contains a dense zig-zag but no crossing route.

## Findings

- At distance 3.0, the route is visibly compressed into a short trace (roughly 80–90 px wide in these captures). The selected P70 diamond remains centered on the endpoint and is easy to identify at both window sizes. At distance 0.25, the zig-zag shape is much clearer, though the bends near P70 remain close together.
- Properties keeps the selected saved point identifiable at either distance: `Saved · Outbound · P70/70`, `(69, 0, 0) m`, and the incoming P69→P70 segment length (`≈2.23607 m`). The compact layout exposes a point-number field and Go; the wider layout also exposes Previous/Next. Source tests cover exact coordinates and both adjacent segment lengths for an interior point, and the previous segment for a final point.
- `Focus point` recenters the camera target on the selected saved vertex. It deliberately preserves orientation, distance, fit bounds, geometry, and simulation results. Therefore it does not enlarge the short trace at maximum zoom-out. Numeric point and segment context resolves which saved vertex/edge is selected, but it does not make neighboring bends visually separable at that scale.
- The renderer continues to build line vertices for every route segment and overlays a screen-sized selected marker. There is no route simplification or hidden geometry in this path.

## Assessment

This is a documented scale tradeoff, not a demonstrated blocker for identifying or inspecting the selected endpoint, and it does not justify changing marker sizing or hiding/decluttering route segments. The existing inspector mitigates point-identity ambiguity; it does not claim to solve visual topology inspection when a long route is zoomed far out.

The broader P2 #9 evaluation is not complete: these captures do not establish behavior for selected interior bends, very long routes beyond this fixture, or overlapping/crossing routes. No failed selection, mistaken route edit, or other concrete workflow failure is evidenced here. Keep the task open for that fixture coverage rather than treating this endpoint result as a blanket validation of dense-route readability.

## Conditional next step

If a follow-up with interior or crossing routes demonstrates a real visual ambiguity, the smallest safe candidate is a separate, explicitly view-only “Inspect local route” camera action. It could center and zoom around the selected point and its adjacent saved vertices while leaving the existing `Focus point` camera-preserving behavior intact. It must keep every saved route segment rendered, preserve all SI geometry and simulation state, and visibly indicate when camera distance limits prevent the neighborhood from filling the view. This report does not recommend implementing that action without such evidence.

If that candidate is evaluated, acceptance should be measurable at both 1000×700 and 1256×756:

1. **Endpoints:** selecting P1 and Pn centers the exact endpoint; its one adjacent segment and endpoint marker remain inside the viewport with at least an 8 px margin where camera limits allow. The inspector reports the correct single adjacent segment and exact SI point.
2. **Interior bends:** selecting a dense-route interior point centers it; both neighboring saved segments remain visible and the inspector identifies both segment indices and lengths. Camera movement changes no route coordinates, route point count, or simulation result.
3. **Overlapping/crossing routes:** both route roles and all of their segments remain present after local inspection; the selected point marker stays attached to its saved vertex, while role/segment context identifies the selected route unambiguously. No crossing or overlapping segment is omitted by the inspection view.
4. **Regression invariant:** compare the submitted line-segment count and saved SI point arrays before and after the view action; both must be unchanged. If a local neighborhood cannot fit within the supported camera range, report that limit rather than silently dropping content.

## Evidence reviewed

- [1000×700, close](1000x700-close.png)
- [1000×700, far](1000x700-far.png)
- [1256×756, close](1256x756-close.png)
- [1256×756, far](1256x756-far.png)
- [Native Wayland marker review](wayland-critic.md)
- Source: `prototypes/workbench-ui/src/main.rs` route summary/context and `Focus point` control; `prototypes/workbench-ui/src/viewport.rs` `CameraState::focus_route_point` and route vertex generation.
