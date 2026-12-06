# True-scale bare-conductor route envelopes

**Date:** 2026-12-06  
**Status:** Source review, automated validation, and native Wayland review pass. A separately labeled detail magnification remains a tracked UX improvement for ordinary wire gauges.

## Scope

The routed V2/V3 viewport now prepares an eight-sided triangle mesh around each saved conductor polyline using the active `WireConfig::diameter()` AWG result. Diameter stays typed in SI meters and is divided by the shared route display extent in `f64`; conversion to `f32` occurs only after finite, positive, and representability checks. The two conductors keep their existing route colors and selected-role tint.

The existing saved SI routes remain authoritative for editing, measurement, and centerline picking. The wire envelope is a renderer-only view of nominal bare metal. A depth-independent centerline is intentionally drawn over the envelope as a measurement and selection guide; it does not encode wire thickness. Project geometry, simulation configuration, results, energy ledger, selected report, and camera fit are not mutated while the mesh is prepared.

This is a faceted render envelope, not a manufacturing solid or a complete CAD topology. It does not model insulation, component poses, terminal attachment, junctions, material appearance, or electrical/thermal physics beyond the existing AWG input.

## Fallbacks and visibility

The true-scale envelope is omitted and the centerline remains when a diameter is unavailable or invalid, the f32 viewport cannot preserve radial offsets, a 180-degree reversal has no stable sweep frame, or the route exceeds the bounded mesh capacity of 1,024 total segments / 65,536 vertices. Each state is exposed as viewport status copy and an accessible label/description. No minimum-pixel thickness is fabricated.

The inspector gives the exact AWG-derived diameter in SI units. Its accessibility description says the envelope may be subpixel at full-scene scale and that the centerline is only a view guide. The initial native Wayland review found AWG 14 remains effectively a one-pixel line at a 20 cm target-plane view and is indistinguishable from its centerline at a 5 m full-scene fit. AWG 0 is visibly faceted at the 20 cm local view. A separate, explicitly labeled magnification/detail view is tracked in P2 #37; the main physical view must remain true scale.

For scale context, an AWG 14 diameter is about 1.63 mm; over a 3 m route extent its normalized diameter is about 0.00054 display units. The viewport preserves that ratio and does not exaggerate it.

The longer caveat initially made the compact route badge overlap the camera controls by 17 px in TestPlatform. The reserved right gutter was increased from 176 px to 210 px when the Focus Point control is absent. Native review later measured a 12 px accessibility-bounds overlap with Fit scene at 1256×756. The badge max width is now 420 px, and TestPlatform requires the Fit scene control to exist and checks at least 8 px clearance whenever their vertical bounds overlap, while retaining checks against camera controls, probe status, and metric scale at 1000×700 and 1256×756. Fresh native Wayland retesting measured 40 px badge-to-Fit clearance at 1000×700 and 16 px at 1256×756; all caveat text remained visible, and native Fit activation and route reselection passed. The report and 27-file evidence manifest are in the [post-fix layout retest](layout-wayland-retest/report.md).

## Validation

The following checks passed on the implementation source:

- Default prototype suite: 315 passed.
- `gpui-test-support` suite: 358 passed.
- Strict all-target Clippy with `-D warnings`.
- `cargo check`, `cargo build`, and `cargo fmt --check`.
- `viewport::tests::awg_reference_diameters_map_to_f64_meters_before_display_radius_conversion` checks AWG 0/AWG 40 SI radius references and preserves diameter ratio under shared route normalization.
- `viewport::tests::rounded_polyline_envelope_has_constant_bare_radius_and_closes_each_end` checks an orthogonal corner, expected triangle count/caps, finite vertices, and the 8-sided nominal radius.
- `viewport::tests::envelope_preparation_reports_fallbacks_without_discarding_route_geometry` checks missing/zero diameter and confirms the valid route still gets an envelope when its peer is omitted.
- `viewport::tests::envelope_omission_is_reported_for_f32_precision_cusps_and_mesh_capacity` checks f32 offset collapse, 180-degree reversal, the mesh segment cap, and the retained route geometry.
- `route_viewport_copy_tests::omitted_envelope_badges_explain_centerline_fallback` checks status and accessible explanations for unavailable, oversized, and unrepresentable envelopes.
- `magnetic_probe_panel_layout_tests::bare_conductor_envelope_badge_is_visible_accessible_and_view_only` checks compact/wide badge bounds, clearance from camera/probe/metric overlays, accessible explanation, fallback copy, and unchanged model/routes/results/ledger/sample/selection/camera state.
- Existing `magnetic_probe_panel_layout_tests::viewport_magnetic_probe_gate_is_accessible_and_view_only` still passes with the longer route badge.
- The independent [final source review](final-source-review.md) confirms the fallback-copy correction and found no new blocker. The follow-up [Fit Scene bounds review](fit-scene-test-review.md) confirms that the compact/wide overlap assertion requires the control to exist.

## Native Wayland results

A fresh native Hyprland Wayland review at 1000×700 and 1256×756 confirmed the true-scale mesh appears as a faceted surface for AWG 0 (8.2514628 mm) at a 20 cm target-plane view. AWG 14 (1.6277266 mm) remains essentially a one-pixel line at that local view and is visually indistinguishable from the centerline at a 5 m full-scene fit. The badge and accessibility copy accurately describe true scale and keep the centerline's selection/measurement role separate. Picking the outbound centerline still selected that route at 1000×700; resizing, local inspection, and Fit scene worked at 1256×756. No simulation ran and no project was saved.

The initial review found the wide badge bounds overlapped the Fit scene bounds by 12 px, although the text was legible and the button worked. After the 420 px width correction, fresh native Wayland at both sizes confirmed positive badge/control clearance, complete visible and accessible caveat text, successful Fit activation, and route selection from the viewport. The user fixture was not changed or saved, and no simulation was run. See the [initial GPU/scale critique](wayland-critic/report.md) and the [post-fix layout retest and captures](layout-wayland-retest/report.md); both SHA256SUMS manifests were verified.

TestPlatform does not create a wgpu device. The automated mesh tests validate CPU geometry and UI state; the native reviews supply actual GPU appearance and layout evidence. The known readability limit for common gauges is tracked separately in P2 #37.
