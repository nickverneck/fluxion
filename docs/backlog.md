# Prioritized implementation backlog

## P0 — headless MVP (provisional slice delivered)

1. [x] Validate user model inputs and reject non-finite/out-of-range derived values.
2. [x] Implement the 48 V Thevenin battery, two physical wires, resistor load, resistance/voltage/current/power reporting, and explicit discharge sign convention.
3. [x] Implement lumped wire heating and ambient convection with fixed-step analytic thermal advancement and a documented energy balance.
4. [x] Implement battery SOC and voltage cutoff event handling with localized stop time.
5. [x] Implement per-run energy ledger with load boundary, retained wire heat, ambient heat, internal battery loss, and visible residual.
6. [x] Export structured Rust reports and round-trip-safe CSV, including termination reason and energy boundary.
7. [x] Add reference tests for Ohm/KVL, AWG geometry, temperature resistance, I²R heating, Newton cooling, battery sag/SOC/cutoff, energy balance, convergence, repeatability, and one-hour operation.
8. [x] Add a CLI demo; the default one-hour case runs in under one second in the recorded environment.
9. [x] Add source-linked Copper IACS and Aluminum 1350 EC H1x profiles with reference conditions, bounded temperature ranges, provenance, and uncertainty caveats. The Aluminum resistance coefficient is a provisional sign/convention inference; these profiles and the reduced-order model do not establish lot-specific or engineering-release predictions. See [material data research](material-data-research.md).

## P1 — renderer decision and desktop workbench

1. [x] Build and run isolated direct-wgpu and Bevy viewport prototypes using Bite GPUI on Linux X11/Vulkan; document the shared-device route and measured limits.
2. [x] Build a small GPUI desktop workbench prototype around the real headless discharge model, with hierarchy, a read-only inspector, a direct-wgpu illustrative viewport, and a background one-hour run. This validates a vertical slice, not the full editing workflow; see [prototype notes](../prototypes/workbench-ui/README.md).
3. [x] Select direct wgpu as the initial viewport renderer and defer Bevy. This does not select a production GPUI distribution; see [viewport decision](decisions/ui-3d-feasibility.md).
4. [ ] Resolve GPUI distribution/license ownership and validate the direct-wgpu bridge under Wayland, resize, high DPI, input, picking, and display pacing before production adoption. Current distribution/source findings and the host limitation are in [GPUI feasibility research](gpui-distribution-research.md); the host was X11, so no Wayland runtime test was claimed.
5. [ ] Extend the prototype into the engineering workbench shell with project save state, command entry, and a component/material library. See the [viewport UX review](ux-review.md) and [workbench UX review](ux-review-workbench.md).
6. [ ] Connect a typed editable property inspector for battery, wires, and load to the same authoritative model used by simulation. The prototype inspector is read-only.
7. [x] Build the direct-wgpu preview as a depth-tested 3D scene with orbit/pan/zoom, resize targets, and synchronized entity highlighting; label its geometry illustrative until it is driven by physical project geometry. X11 orbit, pan, zoom, reset, and selection were reviewed; resize behavior still needs validation.
8. [ ] Add object picking and unit-aware geometry scale so viewport selection and measurements map to stable project entities.
9. [ ] Add independent Run/Pause/Resume/Single Step/Run Until controls with asynchronous execution, cancellation, and cutoff status. The prototype keeps a resumable model/state/report session with an absolute target, checks pause/cancel between steps of at most 1 s, and preserves the fresh one-hour path. Review fixes are implemented and covered by unit tests. Final independent code review and live keyboard/pointer validation at the 1000×700 minimum are pending. See the [run-controls UX review](ux-review-run-controls-round1.md).
10. [x] Add time plots and the energy ledger view with units, component identity, and visible residual tolerance. The workbench retains actual reports, plots current/terminal-and-load-voltage/per-wire temperatures, shows the aggregate ledger boundary, and exposes a blank-by-default tolerance assessment. Independent code review and fresh round-6/round-7 hands-on UX reviews passed. See [prototype notes](../prototypes/workbench-ui/README.md), [round 6](ux-review-workbench-round6.md), and [round 7](ux-review-workbench-round7.md).
11. [ ] Test keyboard access, focus, accessible names and selected state, resize, X11/Wayland, and two display scales; run another task-based UX review on the engineering workflow. Fresh X11 reviews are in [round 2](ux-review-workbench-round2.md) and [round 3](ux-review-workbench-round3.md). Keyboard and layout paths are verified on X11; native screen-reader behavior, the Run disabled-state announcement, tree tab-stop semantics, Wayland, high-DPI transitions, and viewport fault injection remain open.
12. Define project schema versioning after the model structs stabilize.
13. [x] Fix completion-status duplication and overflow; display the energy boundary in readable language and retain stop/error states. See [workbench UX review](ux-review-workbench.md).
14. [x] Derive hierarchy summaries from the simulation model and wrap long inspector values. Short-window vertical clipping remains under #17.
15. [x] Make viewport failure/recovery state reactive in the UI and clear stale errors after a successful draw. Runtime fault injection remains to be validated under #11.
16. [x] Add keyboard focus, visible focus indication, keyboard selection/actions, accessible names and selected state, and verify the workbench with keyboard-only input. XTest verified hierarchy selection, Fit, Reset, and exactly-once Run activation with both Enter and Space. Dynamic Run text explains when activation is unavailable; native announcement semantics remain under #11.
17. [x] Verify responsive panel/preview layout and unclipped metrics at 1280×800, 1920×1080, and the documented minimum window size. The measured client sizes were 1256×756, 1876×1036, and 1000×700; a 756×556 request is clamped to the minimum. The earlier tall X11 check and updated camera tests cover tall framing. See [workbench UX follow-through](ux-review-workbench-round2.md) and [round 3](ux-review-workbench-round3.md).
18. [x] Replace ambiguous demo-unsaved status with explicit read-only/demo state; give result snapshots a visible run identity.
19. [x] Add a view-oriented X/Y/Z gizmo to the direct-wgpu viewport with signed-axis snaps, a camera-projected positive-axis triad, and clear separation from physical scale. Fresh code review passed; round-5 UX review confirmed the cues and controls are clear at 1000×700 and 1256×756, with all six snaps, orbit, pan, zoom, and keyboard activation verified. Wayland, screen-reader and high-DPI validation remain under #11. See [workbench prototype notes](../prototypes/workbench-ui/README.md), [wgpu UX review](ux-review-wgpu.md), and [workbench UX review rounds 4](ux-review-workbench-round4.md) and [5](ux-review-workbench-round5.md).
20. [x] Improve default camera framing so the whole illustrative scene has margins, and add a Fit Scene action after pan/zoom; validate at 1280×800, 1920×1080, and the tall X11 viewport. Camera-bound tests cover tall and landscape aspects; live Fit after zoom and Reset after zoom passed. See [wgpu UX review](ux-review-wgpu.md) and [workbench UX follow-through](ux-review-workbench-round3.md).
21. [x] Complete and independently validate the projected positive-axis triad with a shared origin, colored stems/arrowheads, and filled toward-camera versus hollow away-camera cues. Fresh code review and round-5 UX review passed across six canonical views and oblique views at 1000×700 and 1256×756. See [workbench UX review rounds 4](ux-review-workbench-round4.md) and [5](ux-review-workbench-round5.md).
22. [x] Add readable numeric plot ticks or point inspection that reports the actual sampled time and SI value. The prototype shows numeric min/max time ticks and min/mid/max value ticks, with seconds on X and the chart SI unit in the title. A fresh code review and round-7 X11 review passed at 1000×700 and 1256×756. See [UX review round 7](ux-review-workbench-round7.md).
23. [x] Make coincident outbound and return wire-temperature traces visually identifiable without altering values. Outbound uses a solid stroke and return a dashed stroke with matching legend samples; the underlying series are still coincident at identical sample coordinates. A fresh code review and round-7 X11 review passed, including scroll access to the full legend. See [UX review round 7](ux-review-workbench-round7.md).

## P2 — circuit and geometry foundations

1. [x] Implement headless DC linear MNA for resistors and ideal independent sources, with typed SI boundaries, sparse faer LU baseline, signed branch results, and analytical/floating/source-loop checks. Faer remains provisional; this does not complete solver bake-off or backend selection.
2. [x] Add a fixed-step backward-Euler RC transient baseline with typed capacitance, explicit capacitor initial voltage, time-stamped samples, signed branch currents, stored capacitor energy, and an analytic charging/convergence reference. This does not validate energy closure, RL/RLC behavior, or solver selection.
3. [x] Extend fixed-step backward-Euler transient assembly to linear RL and series-RLC cases with typed inductance, explicit initial inductor current, zero-time KCL validation, signed branch currents, per-inductor stored energy, and analytic/convergence references. Add per-step source/resistor/storage accounting and separately expose backward-Euler numerical dissipation; fresh review confirms voltage/current-source signs, initial stored energy, and RC/RL/RLC closure within the declared MNA tolerance. This is a linear transient balance, not the battery/thermal ledger or sparse-backend selection. See [numerical methods](numerical-methods.md).
4. [ ] Complete the sparse solver bake-off and backend decision; benchmark conditioning and performance on representative larger networks before changing the provisional faer choice. The first 65–4,097 order faer/rsparse release comparison found similar fixture performance with run-to-run timing variation; KLU, formal condition/rank diagnostics, and FFI packaging remain open. See [solver evaluation](mna-solver-evaluation.md).
5. Add nonlinear Newton control and general rank-revealing singular/convergence diagnostics.
6. Design stable physical entity identifiers shared by schematic and 3D representations.
7. [x] Evaluate Truck STEP IO and mesh outputs against pinned cube and torus STEP fixtures. Truck 0.3.0/meshalgo 0.4.0 round-trip and welded-mesh checks passed; imported units have no typed SI context, so keep it out of production geometry until explicit unit conversion and broader fixture tests exist. See [Truck evaluation](truck-geometry-evaluation.md).
8. [x] Add headless analytical B-field references for an infinite straight wire, a circular-loop axis, and an ideal long air-core solenoid. Fresh review confirmed signs/equations and the 2022 CODATA vacuum permeability; the models explicitly exclude finite geometry, end effects, and core materials. See [analytical magnetics](analytical-magnetics.md).
9. [x] Give the view widget distinct, fully visible `CAMERA AXES` and `SNAP VIEW` headings; verify text fits at the 1000×700 client minimum. X11 checks also confirmed both headings at 1256×756. See [workbench UX review round 4](ux-review-workbench-round4.md).
10. [x] Increase the six signed snap controls to 56×24 px hit areas while preserving fixed positions and minimum-window fit. Layout regression tests confirm the buttons meet the 24 px height and fit inside the 1000×700 client viewport; X11 checks covered the minimum and 1256×756 sizes. See [workbench UX review round 4](ux-review-workbench-round4.md).

## P3 — multiphysics research

1. Add 2D/axisymmetric electromagnetic FEM and convergence studies.
2. Add spatial thermal model and electrical-thermal coupling.
3. Add induction, mechanical dynamics, motor/generator, and subsystem energy ownership.
4. Add checkpoint/replay, parameter sweeps, and optimization over validated model outputs.
5. Evaluate GPU physics only after CPU profile and precision comparison.

## Safe parallel work

- Dependency/renderer feasibility can proceed separately from headless physics if it only owns its prototype and decision document.
- Analytical material/source research can proceed separately from implementation once supported properties and reference conditions are specified.
- Independent reference-test review can proceed once the expected equations and assumptions are written down.
- Do not parallelize two tasks over the same public data structures or numerical ledger until the shared interface is agreed. Keep one integrator responsible for the simulation API and energy ownership.
- UI shell and source-backed material-data research can proceed in parallel while keeping the headless API stable; do not add Bite GPUI/renderer dependencies to `electrocad-simulation`.
