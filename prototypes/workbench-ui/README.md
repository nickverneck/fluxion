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
- Displays the final sampled current, battery terminal voltage, state of charge, wire temperature, load voltage, and raw energy residual with units. The engine does not configure an energy-residual acceptance tolerance or pass/fail status; the UI says so explicitly. The displayed accounting boundary is battery chemical and wire thermal stores, with load, battery heat, and wire heat leaving to ambient.
- Renders a mesh-based 3D battery, conductor loop, load, and floor grid with a depth buffer through direct wgpu into a same-device `WgpuSurface`, then hands the texture to GPUI. The default camera fits the full scene bounds with margin; `Fit scene` restores that framing while keeping the orbit, and `Reset view` restores the default orbit and framing. The camera also supports left-drag orbit, middle/right-drag pan, and wheel zoom. Selecting a hierarchy item changes the matching mesh color. The scene is illustrative and **not to scale**; it is not generated from physical geometry and does not show electric or magnetic field results.
- Labels the project `READ-ONLY DEMO · NO PROJECT FILE` and displays a per-session run number. Hierarchy and inspector panels scroll vertically, and wheel input over either panel stays inside that panel rather than zooming the camera. Panel widths and spacing contract for narrower windows; the configured and measured minimum client size is 1000×700 px (1004×704 px outer X11 window with decorations in the test environment). Requests below that size are clamped by the window manager.
- Supports keyboard navigation through the four hierarchy entries and Fit scene, Reset view, and Run controls. Use Tab/Shift+Tab to move focus, Up/Down in the hierarchy, and Enter/Space to activate. Focus has a visible outline. The UI exposes labels and roles through GPUI's accessibility tree, but this prototype has not been verified with a screen reader and makes no screen-reader support claim.
- Reports viewport initialization and draw errors in an overlay. A lightweight GPUI timer observes the canvas error slot and refreshes the view when the error changes; the overlay clears after a successful redraw.

The copper IACS and aluminum 1350 EC H1x profiles use source-linked reference data and include validity ranges and provenance in the engine. Their constants are still provisional approximations: they do not identify a particular conductor lot, some values are rounded or proxies, and the aluminum resistance coefficient is inferred from cited data. The inspector shows the profile names and valid temperature ranges. The demonstration model uses a flat battery open-circuit voltage, no battery thermal state, and lumped wire thermal states with fixed-ambient convection. These assumptions are called out in the inspector and prototype status label. The inspector is read-only; edits, project persistence, meshing, field visualization, and object picking are outside this slice.

## Licensing note

Cargo package metadata for Bite GPUI 1.25.203 reports Apache-2.0, while the Bite GPUI repository identifies GPL-3.0. This discrepancy is unresolved. `gpui_interop` 0.2.1 reports Apache-2.0. Treat this prototype as a feasibility artifact and resolve package/source licensing and the complete dependency license graph before distribution or adoption.

## Validation coverage

The prototype is formatted, checked, tested, and linted with Rust 1.97.1. CPU camera tests project all eight scene-bound corners at aspect ratios 0.35, 0.75, 1.0, and 1.6; after orbit, pan, and zoom, `Fit scene` restores a fitting view at tall and landscape aspects. On Linux X11 (3840×2160 display), the current layout was visually inspected at 1000×700, 1256×756 (approximately a 1280×800 outer window), and 1876×1036 (approximately a 1920×1080 outer window). The 1256×756 and 1876×1036 captures show the complete layout without title, controls, or simulation-status collisions; at the minimum, lower hierarchy and inspector content is reachable by wheel scrolling. XTest wheel input over both side panels scrolled their content without changing the camera, while wheel input over the viewport still zoomed. After zooming, focusing the first hierarchy row, pressing Tab six times, then Enter focused and activated `Reset view`; the default camera framing returned. Pointer selection, hierarchy keyboard selection, Fit scene, and Run activation were also verified in prior X11 checks. Viewport error notification and clearing are wired but were not fault-injected end to end. Wayland, resize transitions, high-DPI transitions, native screen-reader behavior, picking, and non-Linux platforms were not exercised. The scene has no picking implementation. Core simulation correctness is validated separately by the headless engine tests; this UI prototype does not add or replace physics validation.
