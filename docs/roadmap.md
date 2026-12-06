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

The reduced-order slice is implemented and tested. Project V6 can optionally
enable the first-order, discharge-only Thevenin `Rp || Cp` battery polarization
branch with exact frozen-resistance RC integration and explicit capacitor
energy accounting. The branch has flat nominal OCV and is not electrochemical.
Copper IACS and Aluminum 1350 EC H1x profile inputs are source-linked and
bounded, while the aluminum coefficient remains provisional. This does not
validate lot-specific properties or engineering-grade system predictions.

## Phase 2 — first desktop workflow

The GPUI/wgpu workbench presents the model hierarchy, a typed partially editable inspector, an illustrative 3D circuit layout, and asynchronous simulation controls. Load resistance, battery capacity/internal resistance/nominal voltage/terminal cutoff, selected-conductor material/AWG/initial temperature, and shared ambient temperature/convection coefficient update the same fully validated model used by simulation. Conductor length is editable for geometry-free V1/V3 designs; routed V2/V3 routes are preserved through Open/Save and derive read-only solver lengths. V3 persists IDs for the four named roles. Initial-temperature drafts are isolated per conductor; ambient temperature and convection use one shared draft each. Candidate model constraints and material profile ranges are enforced atomically; a changed valid edit clears stale results and restarts the next run at t=0. The project title and battery hierarchy summary follow the configured nominal voltage. Battery SOC cutoff remains read-only. Battery properties remain within the flat-OCV equivalent-circuit model, with no electrochemical or battery thermal state. The Battery inspector presents each editable value once, while SOC cutoff remains a read-only summary. Fresh code review passed for wire geometry, temperature, voltage, and convection fields. Round 16 independently verified voltage/cutoff edits, invalid-edit result retention, dynamic labels, selection persistence, and a new run stopping at the changed cutoff at 1000×700 and 1256×756. Round 17 verified scrolling to thermal controls, an Outbound initial-temperature update to 40 °C, and shared ambient persistence at 30 °C after switching to Return, whose initial temperature remained 25 °C. The round-17 Xvfb session exited before convection Apply, wide-size review, or post-edit simulation; those live paths remain unverified. Shared convection tests confirm zero is accepted, derived overflow is rejected, and positive convection lowers the lumped temperature rise in the tested 300 s step. Round-13 managed i3/Xvfb UX review verified selected-wire geometry editing before temperature controls were added. Round 15 could not reach the temperature controls. Its direct-wgpu scene has a depth target, interactive camera, and reviewed signed-axis orientation widget; it is not physical geometry or simulation-field data. The prototype has a documented 1000×700 minimum, scrollable side panels, keyboard navigation, and responsive X11 layouts. It retains real run reports, plots current/voltage/per-wire temperatures with numeric time/value ticks, and shows an aggregate energy ledger with blank-by-default caller-configured tolerance. Outbound and return temperatures use distinct solid/dashed strokes without changing their samples. The controls keep simulation time independent from rendering and support a retained resumable session, absolute Run Until, Pause, Resume, Single Step, Cancel, and localized cutoff status. Fresh code review and round-8 task-based Xvfb UX review passed the control workflow at 1000×700, including the 34,345-report SOC cutoff; tests cover clock precision, zero-report solver errors, and bounded long-history charts. Round-9 code and live UX reviews passed the load-resistance editor. Rounds 11 and 12 confirmed battery edit validation, result invalidation, t=0 restart, monotonic run identity, parameter effects, keyboard Apply, active-run locking, and the single-value inspector. The noncompact simulation-bar defect is fixed and passed managed i3/Xvfb review across four client sizes, selection redraw, resize in both directions, and a one-hour run followed by wide resize (round 10). The headless `electrocad-project` crate reads strict V1/V2/V3 project JSON and writes V3 with typed conversion, routed geometry, persistent fixed-role IDs, and whole-model validation. The workbench now offers GPUI Open and Save As pickers alongside typed-path Open/Save; Linux depends on XDG Desktop Portal FileChooser support. Open file filters and an initial Open directory are unavailable in the pinned API. A 2026-12-03 native Hyprland review confirmed GTK portal Open/Save selection and cancellation, dirty-state Keep, successful V3 Open, status and focus return, and Save chooser defaults. A separate scale-1 review verified the visible Save As action, focus sequence, no-overlap two-row layout, and chooser activation at 1000×700 and 1256×756; X11, overwrite confirmation, portal failure, Orca, and fractional scale remain open. See [project format](project-format.md) and [file picker notes](project-file-dialogs.md). Wayland/high-DPI and screen-reader validation, viewport error fault injection, arbitrary route creation/removal, and physical rendering remain open; V2/V3 route persistence and existing route-point editing/jumps are integrated while the viewport remains route-only for routed projects. Keep expensive work off the UI thread. The UI reports model fidelity and errors; it does not redefine solver state.

## Phase 3 — geometry and field preview

Introduce physical wire routing, stable entity references, camera/picking, and analytical Biot–Savart previews. Show units, legends, sampling values, and approximation labels. Validate straight-wire and loop magnetic field references before broad field visualization.

## Phase 4 — numerical multiphysics

The headless circuit crate has reviewed linear DC MNA and fixed-step backward-Euler RC/RL/series-RLC baselines. Each transient sample includes a signed per-step source/resistor/storage balance and separately reports the method's numerical dissipation, checked against discrete references. The faer/rsparse sparse-solver comparison is an initial benchmark only; KLU, formal condition/rank diagnostics, and backend deployment checks remain open. Introduce 2D/axisymmetric FEM, spatial thermal solvers, nonlinear magnetic materials, induction, and mechanical coupling one vertical slice at a time. Select meshing and sparse solvers from reference benchmarks and convergence evidence.

## Phase 5 — research capabilities

Consider 3D FEM, advanced battery models, optimization, GPU compute, history/replay, and simulation branches. Require validated physical objectives before optimizing designs.

## Current boundaries

Phase 0 and Phase 1 are delivered; Phase 2 is active as an isolated workbench prototype. The headless project library strictly reads V1–V6 and writes V6, preserving routes, persistent IDs, route attachments, terminal locations, and the optional battery polarization design input. V1–V5 migrate with the branch disabled. The workbench displays the branch settings and flat-OCV/discharge-only assumptions without editing them. Do not scaffold all future crates. Direct wgpu is the selected initial viewport renderer; GPUI distribution and production integration remain contingent on license, Wayland, and device validation. Bevy is deferred and is not a simulation dependency.
