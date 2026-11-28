# UI/UX critic review

## Scope

This review covers the runnable `prototypes/ui-feasibility` GPUI/Bite-GPUI + Bevy viewport demo. It is not an ElectroCAD desktop application: the project hierarchy, component library, property inspector, schematic editor, simulation controls, plots, energy dashboard, and diagnostics workflow do not exist yet. The recommendations below are tasks for the next UI slice, not claims about implemented behavior.

## What I inspected

- Read the prototype README and pinned reproduction script.
- Launched the already-built `interop_bevy` binary on the available X11 session, captured a desktop screenshot, and inspected the window.
- A clean `repro.sh --run-bevy` rebuild attempt hit the temporary filesystem's disk quota while compiling the 720-package graph. I then ran the binary from the earlier pinned checkout at `/tmp/electrocad-gpui-interop/target/debug/interop_bevy`.
- The observed run was on Linux X11/Vulkan with an NVIDIA RTX 3080. The window showed a 7×7 cube scene, controls, and render timing. Runtime logs reported about 29 fps after warmup, with approximately 0.02–0.09 ms for texture composition and zero CPU-copy transport. This is below the 60 fps goal and is a feasibility measurement, not an optimization result.
- The displayed controls were `Pause`, `Speed 1.0×`, `Palette · Ember`, `Reset view`, and `Probe`; the viewport hint said “drag to orbit · scroll to zoom.” The right panel showed frame, engine, and adapter timing/identity data.

## Observed findings

### Works in the tested run

- GPUI owns one application window containing a Bevy-rendered viewport and ordinary GPUI controls/telemetry.
- The benchmark clearly labels the same-device texture route and reports zero CPU copies. This is useful engineering instrumentation for the prototype.
- Controls are grouped in a dedicated left panel, the viewport occupies the center, and performance diagnostics are separated at the right. At the captured window size, the three roles were easy to distinguish.
- The simulation-looking animation is only a rotating/pulsing cube benchmark; there is no ElectroCAD design or physics state represented.

### Not verified

- I did not click the controls or manually orbit/zoom. The source contains handlers, but behavior and input feedback were not exercised in this review.
- Keyboard navigation, focus indication, screen-reader labels, and shortcut discoverability were not verified.
- Resize, high-DPI transitions, Wayland, object selection/picking, and selection feedback were not exercised.
- Bevy's 3D depth-tested render path ran, but UI/3D shared depth was not tested and is not available through the demonstrated compositing boundary.
- The 29 fps result did not meet the 60 fps target. The prototype reports that the host X11 cadence is about 33 ms, so this run does not isolate application performance from the host display cadence.

## Prioritized tasks for the next UI slice

### P0 — Create an engineering workbench shell

Add a real ElectroCAD window with a project title/tab, save state, command entry, and persistent simulation status. Retain the three-pane workstation pattern, but give the central viewport and engineering data the available space. The current prototype's renderer controls and frame counters should become developer diagnostics, not the main user-facing workflow.

**Acceptance criteria**

- Opening the app presents a named example project and indicates unsaved/saved state.
- A command/search entry is reachable by keyboard and has a visible shortcut.
- Main areas can be resized without hiding the viewport or its status indicators at 1280×800 and 1920×1080.
- The interface identifies the active fidelity/model assumptions and presents solver errors in a persistent, readable status area.

### P0 — Connect hierarchy and component library to one project model

Show the battery, outbound wire, return wire, and load as selectable project entities. Provide a component/material library that adds entities to the same authoritative model; selection should be shared between hierarchy, schematic, and viewport when those views are added.

**Acceptance criteria**

- The example project tree contains the same four physical entities used by the headless simulation.
- Selecting an entity highlights the same ID in every open view; there is no copied per-view physical object.
- Add/remove actions change the project model and mark the project dirty.
- Empty, selected, and invalid-connection states are visible and explain the next action.

### P0 — Add a typed property inspector

Expose battery voltage/capacity/internal resistance/cutoffs, wire material/AWG/length/ambient, and load resistance. Use explicit unit suffixes and validate input before it reaches the simulation model. Mark the current copper/aluminum constants and battery/thermal assumptions as provisional in the UI.

**Acceptance criteria**

- Every numeric field displays its unit and accepted range; invalid/non-finite values cannot be applied.
- Validation errors identify the field and keep the last valid model intact.
- Material provenance/valid-range metadata and unsupported effects can be opened from the inspector.
- Changing a property updates both the design summary and the next simulation run from the same model instance.

### P0 — Define viewport navigation and selection feedback

Use explicit orbit, pan, zoom, fit-to-scene, and selection behavior. Include a grid/axes or orientation cue, unit-aware scale, selection outline, and a compact coordinate/value readout. Reserve overlays for legends and field scales; keep renderer/debug statistics behind a diagnostics toggle.

**Acceptance criteria**

- Left drag orbits, middle drag pans, wheel zooms, and a visible control resets/fits the view; each action has keyboard-accessible alternatives.
- Clicking a modeled entity selects it and synchronizes the hierarchy/inspector; empty-space clicks clear selection.
- Resize and display-scale changes preserve aspect ratio, usable text size, and picking coordinates.
- On Linux, the viewport is exercised under both X11 and Wayland; high-DPI behavior is checked at two scale factors.
- A 60 fps target is measured on the target RTX 3080-class system with the host/display cadence recorded separately; the UI shows an understandable degraded-rendering status if the target is missed.

### P1 — Make simulation control visibly separate from viewport playback

Add Run, Pause, Resume, Single Step, and Run Until controls backed by the headless engine. Display simulation time, current solver step, wall-clock progress, and stop reason. The current viewport demo's animation speed control must not be mistaken for physics time control.

**Acceptance criteria**

- Simulation time changes only through engine stepping and is independent of rendering cadence.
- Pause prevents further physics steps; single-step advances exactly one configured solver step.
- Battery cutoff produces a visible timestamped event and leaves the final state inspectable.
- A long run leaves the UI responsive and can be cancelled without presenting stale results as current.

### P1 — Add synchronized plots and an energy ledger view

Plot current, terminal/load voltage, both wire temperatures, and battery SOC against simulation time. Add a separate energy panel for chemical store decrease, battery internal heat, load-boundary energy, wire stored heat, ambient transfer, and signed numerical residual.

**Acceptance criteria**

- Axes, values, and tooltips show physical units; legend entries map to stable component IDs.
- Selecting a time sample highlights the matching run report and component in the inspector/viewport.
- The energy panel clearly states the modeled system boundary and distinguishes retained wire heat from energy leaving to the load/ambient.
- The residual is never hidden; exceeding the configured tolerance produces an explicit visual warning.

### P1 — Add accessible, discoverable interactions

Provide keyboard focus styles, tab order, shortcut reference, accessible names for icon-only controls, and readable contrast. Ensure the command path and menus can perform all essential actions without pointer-only interactions.

**Acceptance criteria**

- Every essential workflow can be completed with keyboard only.
- Focus remains visible in the hierarchy, inspector, viewport tools, and simulation controls.
- Screen-reader names include units and active/disabled state for controls.
- High-DPI text and color-scale annotations remain legible at the tested scale factors.

## Suggested order

1. Build the workbench shell, project hierarchy, inspector, and simulation controls around the existing headless example.
2. Add a simple 2D/3D viewport with entity picking and synchronized selection.
3. Add time plots and the energy ledger with explicit boundary labels.
4. Re-run a task-based critic pass on the actual engineering workflow, then validate Wayland, high DPI, and interaction behavior.
