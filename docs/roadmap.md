# Roadmap

## Phase 0 — research and feasibility

- [x] Inspect repository; workspace was empty.
- [x] Establish a minimal two-crate workspace root for units and simulation.
- [x] Propose model/state/API boundary and numerical limits.
- [x] Build isolated GPUI/Bevy and GPUI/wgpu feasibility prototypes; record the tested path and limits.
- [x] Select direct wgpu as the initial viewport renderer and defer Bevy; GPUI distribution and production integration still require Wayland/device and license/maintenance review.
- [x] Pin the workspace to Rust 1.97.1, which covers the checked Bevy 0.20.1 candidate.
- [ ] Confirm the final dependency MSRV and Linux Wayland build after selecting a GPUI distribution.
- [x] Complete the I²R heating and battery terminal-sag references with stated assumptions and tolerances.

## Phase 1 — headless electrical/thermal MVP

Build a deterministic headless model with configurable 48 V battery, capacity/internal resistance, two conductors, copper/aluminum, AWG 0–40 cross-section, lengths, ambient, resistive load, temperature-dependent resistance, heating/cooling, cutoff, and a per-run energy ledger. Direct metric-area input is future work. Export structured results and round-trip-safe CSV. Complete one simulated hour without waiting an hour in wall time for supported tolerances.

Acceptance requires unit/integration tests against analytical calculations, a clear event result at battery cutoff, a visible numeric energy residual, and repeatable results. State model assumptions; do not imply general SPICE/field accuracy.

The reduced-order slice is implemented and tested. Copper IACS and Aluminum 1350 EC H1x profile inputs are now source-linked and bounded, while the aluminum coefficient remains provisional. This does not validate lot-specific properties or engineering-grade system predictions.

## Phase 2 — first desktop workflow

The GPUI/wgpu workbench presents the model hierarchy, a partially editable inspector, an illustrative 3D circuit layout, and asynchronous simulation controls. Load resistance is the first typed editable property and updates the same validated model used by simulation; battery and wire properties remain read-only. Its direct-wgpu scene has a depth target, interactive camera, and reviewed signed-axis orientation widget; it is not physical geometry or simulation-field data. The prototype has a documented 1000×700 minimum, scrollable side panels, keyboard navigation, and responsive X11 layouts. It retains real run reports, plots current/voltage/per-wire temperatures with numeric time/value ticks, and shows an aggregate energy ledger with blank-by-default caller-configured tolerance. Outbound and return temperatures use distinct solid/dashed strokes without changing their samples. The controls keep simulation time independent from rendering and support a retained resumable session, absolute Run Until, Pause, Resume, Single Step, Cancel, and localized cutoff status. Fresh code review and round-8 task-based Xvfb UX review passed the control workflow at 1000×700, including the 34,345-report SOC cutoff; tests cover clock precision, zero-report solver errors, and bounded long-history charts. Round-9 code and live UX reviews passed the load-resistance editor at 1000×700, including validation, keyboard application, no-op preservation, and a fresh t=0 run using 12 Ω. Managed i3 follow-up confirmed that the no-results simulation bar is blank above the 1180 px compact-width breakpoint and appears only after a compact-width run; backlog #24 tracks the required fix and UX recheck. Also open are Wayland/high-DPI and screen-reader validation, viewport error fault injection, project persistence, battery/wire property editing, and picking. Keep expensive work off the UI thread. The UI reports model fidelity and errors; it does not redefine solver state.

## Phase 3 — geometry and field preview

Introduce physical wire routing, stable entity references, camera/picking, and analytical Biot–Savart previews. Show units, legends, sampling values, and approximation labels. Validate straight-wire and loop magnetic field references before broad field visualization.

## Phase 4 — numerical multiphysics

The headless circuit crate has reviewed linear DC MNA and fixed-step backward-Euler RC/RL/series-RLC baselines. Each transient sample includes a signed per-step source/resistor/storage balance and separately reports the method's numerical dissipation, checked against discrete references. The faer/rsparse sparse-solver comparison is an initial benchmark only; KLU, formal condition/rank diagnostics, and backend deployment checks remain open. Introduce 2D/axisymmetric FEM, spatial thermal solvers, nonlinear magnetic materials, induction, and mechanical coupling one vertical slice at a time. Select meshing and sparse solvers from reference benchmarks and convergence evidence.

## Phase 5 — research capabilities

Consider 3D FEM, advanced battery models, optimization, GPU compute, history/replay, and simulation branches. Require validated physical objectives before optimizing designs.

## Current boundaries

Phase 0 and Phase 1 are delivered; Phase 2 is active as an isolated workbench prototype. Do not scaffold all future crates. Direct wgpu is the selected initial viewport renderer; GPUI distribution and production integration remain contingent on license, Wayland, and device validation. Bevy is deferred and is not a simulation dependency.
