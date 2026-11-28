# ElectroCAD workbench UI prototype

An isolated, experimental GPUI desktop shell for the headless ElectroCAD discharge model. This is a UI integration slice, not a complete CAD editor or a validated engineering workstation.

## Run on Linux

Use Rust 1.97.1 and a working X11 or Wayland desktop with the native libraries required by GPUI/wgpu. From the repository root:

```sh
./prototypes/workbench-ui/run.sh
```

The wrapper uses an independent directory at the root ignored `target/workbench-ui` path by default. `Cargo.toml` pins Bite GPUI 1.25.203, `gpui_interop` 0.2.1, and direct `wgpu` 30.0.2. Its generated `Cargo.lock` is local to this nested workspace. The UI depends on the root `electrocad-simulation` and `electrocad-units` crates by path; it is not a member of the main Cargo workspace.

## What the slice does

- Shows the demo model's battery, outbound and return conductors, and resistive load in a selectable hierarchy. The read-only inspector reflects the selected entity and uses the engine configuration (48 V, 20 Ah, 0.08 Ω internal resistance, copper AWG 12, 2 m per conductor, 24 Ω load, 25 °C ambient).
- Runs `demonstration_model()` through `run_until` on GPUI's background executor for up to one simulated hour with a 1 s maximum step. The fixed-step engine can stop early at its configured battery cutoff. The UI remains on its own event loop while the calculation runs.
- Displays the final sampled current, battery terminal voltage, state of charge, wire temperature, load voltage, and energy residual with units.
- Renders a mesh-based 3D battery, conductor loop, load, and floor grid with a depth buffer through direct wgpu into a same-device `WgpuSurface`, then hands the texture to GPUI. The camera supports left-drag orbit, middle/right-drag pan, wheel zoom, and Reset view. Selecting a hierarchy item changes the matching mesh color. The scene is illustrative and **not to scale**; it is not generated from physical geometry and does not show electric or magnetic field results.

The copper IACS and aluminum 1350 EC H1x profiles use source-linked reference data and include validity ranges and provenance in the engine. Their constants are still provisional approximations: they do not identify a particular conductor lot, some values are rounded or proxies, and the aluminum resistance coefficient is inferred from cited data. The inspector shows the profile names and valid temperature ranges. The demonstration model uses a flat battery open-circuit voltage, no battery thermal state, and lumped wire thermal states with fixed-ambient convection. These assumptions are called out in the inspector and prototype status label. The inspector is read-only; edits, project persistence, meshing, field visualization, and object picking are outside this slice.

## Licensing note

Cargo package metadata for Bite GPUI 1.25.203 reports Apache-2.0, while the Bite GPUI repository identifies GPL-3.0. This discrepancy is unresolved. `gpui_interop` 0.2.1 reports Apache-2.0. Treat this prototype as a feasibility artifact and resolve package/source licensing and the complete dependency license graph before distribution or adoption.

## Validation coverage

The prototype was formatted, checked, tested, and built with Rust 1.97.1. Its camera bounds test passes. The updated 3D view was launched on Linux X11 and checked with pointer injection: left-drag changed the camera orbit and wheel input changed zoom; hierarchy selection had previously been verified to update inspector and preview highlight. Pan and Reset view are wired but were not independently exercised in this pass. Wayland, resize transitions, high-DPI transitions, picking, keyboard navigation/accessibility, and non-Linux platforms were not exercised. The scene has no picking implementation. Core simulation correctness is validated separately by the headless engine tests; this UI prototype does not add or replace physics validation.
