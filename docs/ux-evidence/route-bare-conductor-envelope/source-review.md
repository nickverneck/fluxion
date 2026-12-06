# Bare-conductor route envelope source review

**Date:** 2026-12-05  
**Reviewed source base:** `d4258c5` plus the uncommitted envelope implementation  
**Verdict:** Core SI mapping, bounded mesh construction, render path, and state boundaries pass review. One medium user-facing fallback-copy correction is recommended before calling the UI complete. No physical-calculation or state-mutation blocker was found.

## Review scope and findings

### M1 — Generalize the visible unrepresentable-geometry reason

`RouteEnvelopeStatus::UnrepresentableGeometry` covers more than a radius that f32 cannot represent. `prepare_route_envelope` also returns it when the polyline sweep cannot create a stable frame, including a 180° reversal, or when `route_display_geometry` cannot prepare the saved geometry. The accessible description mentions radius **or corner geometry**, but the visible badge says `RADIUS NOT REPRESENTABLE AT THIS SCALE` (`prototypes/workbench-ui/src/main.rs:86–87,18030–18055`; `prototypes/workbench-ui/src/viewport.rs:1604–1608,1639–1660`). On a cusp, this tells the user that changing wire size may solve a route-geometry problem. Use a broader visible reason such as `GEOMETRY NOT REPRESENTABLE`, or split the status so its cause remains specific. Update the copy regression with it.

This copy issue does not change the mesh or simulation output. The current fallback remains explicit that no thickness is fabricated and centerlines are view guides.

### Low — Profile route-mesh preparation before increasing its cap

`viewport_panel` calls `prepare_route_envelope` while building the Workbench view. That function allocates and rebuilds the CPU triangle list for both routes; the bounded worst case is 65,536 vertices before the draw callback writes it to the GPU buffer. This is bounded and there is no evidence of a responsiveness regression, so no caching change is required here. Measure preparation/draw cost on representative longer routes before raising the 1,024-segment limit or adding more per-frame geometry.

## Checks

- Confirmed `SimulationConfig::conductors` is explicitly ordered outbound then return, and `WireConfig::diameter()` derives nominal bare AWG diameter independently of material and route length.
- Confirmed normalization uses the existing shared SI route extent. The radius remains `f64` through `(diameter_m * 0.5) / meters_per_display_unit`; non-finite/nonpositive input and f32 underflow/overflow are rejected. Generated vertex offsets are then checked for finite, non-collapsed positions and a bounded radial error before mesh publication.
- Confirmed capacity is checked before mesh construction: at most 1,024 route segments and 65,536 envelope vertices. Unavailable configuration, unrepresentable route/radius/frame, or excess capacity leaves the saved centerlines available and reports a viewport status.
- Confirmed the eight-sided triangle envelope uses capped ends and parallel-transport frames; exact reversal cusps fall back rather than constructing a folded mesh. The mesh is a faceted view envelope, with no claim of CAD/manufacturing-grade topology.
- Confirmed envelope rendering uses its own bounded vertex buffer and depth-tested triangle pipeline. Existing route-centerline vertices still feed the current centerline picking/editing path. The centerlines render afterward as view guides and do not write depth.
- Confirmed the envelope is prepared from the existing simulation model's AWG inputs without changing the project geometry, design configuration, results, energy ledger, selected sample, role selection, or camera. The TestPlatform state-invariance regression covers these values at both requested window sizes.
- Confirmed the ready/fallback accessibility descriptions identify the nominal bare-metal scale, centerline-guide role, omitted insulation/terminal/component poses, and no-fabricated-thickness behavior. TestPlatform asserts clearance from camera controls, probe status, and metric ruler at 1000×700 and 1256×756.

## Independent focused validation

- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml envelope`: **8 passed** (includes the four new envelope geometry/status tests and existing chart-envelope tests matching the filter).
- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support bare_conductor_envelope_badge_is_visible_accessible_and_view_only`: **1 passed**.

The implementation report records the full prototype and TestPlatform suite counts, strict Clippy, `cargo check`, `cargo build`, and formatting results. Actual GPU appearance and subpixel perception still require the separate native Wayland critique; this review does not treat TestPlatform as wgpu rendering evidence.
