# UX review: direct-wgpu 3D workbench

## Scope and evidence

This review covers the direct-wgpu 3D workbench prototype running in the
available Linux X11 desktop. I inspected app-only captures under the ignored
`target/workbench-ui` directory and used XTest pointer events. No full-desktop
capture is retained.

Implementation-pass app-only captures showed the result of orbit and wheel
zoom input. In this review I independently exercised the following on the live
window:

- Middle-button drag panned the scene.
- Clicking **Reset view** after orbiting and panning returned the camera to its
  default pose.
- Selecting Battery, Outbound wire, Return wire, and Load updated the inspector
  and changed the corresponding mesh highlight.
- Clicking **Run 1 hour** produced the completed 3600 s result: 1.992 A,
  47.841 V terminal voltage, 90.04% SOC, 25.33 °C wire temperature, and a
  `-2.976e-8 J` energy residual.

The preview clearly identifies itself as a 3D layout cue that is not to scale
and contains no field data. The current scene is generated from illustrative
meshes, not project geometry. Physics remains in the independent headless
engine.

Keyboard-only operation, Wayland, resize transitions, high-DPI changes, screen
reader names, and object picking were not tested. Pan and Reset worked in this
pass, resolving the previous prototype note that they were only wired.

## What works

- The depth-tested scene gives the battery, two conductors, and load a clear
  spatial arrangement. The complete loop fits after the camera-fit adjustment.
- Orbit, pan, zoom, and reset operate independently from simulation time.
- Hierarchy selection visibly highlights the matching preview mesh and updates
  the property inspector.
- The simulation result strip is shorter than the earlier version and keeps
  current, voltage, SOC, temperature, and residual visible.
- Labels disclose that this scene is illustrative and contains no field data.

## Findings and tasks

### P1 — Make the preview useful across viewport aspect ratios

On the tested tall X11 display, the loop occupies only a small portion of the
viewport height, and the battery body is clipped against the left edge in the
default reset view. The camera also allows pan and zoom positions that move
parts of the loop beyond the viewport. Reset restores the default view, but the
current controls do not offer an explicit fit-to-scene action after a pan or
zoom.

**Acceptance criteria**

- Verify framing at 1280×800, 1920×1080, and the available tall viewport.
- The initial camera uses the available viewport area, keeps the full battery,
  both wire routes, and load visible with margins, and preserves the declared
  illustrative status.
- A visible **Fit scene** action restores all four entities to view after
  arbitrary pan/zoom; **Reset view** may remain the separate default-pose
  action.
- Resize preserves aspect ratio and does not clip the scene or controls.

### P1 — Keep long inspector values inside the panel

At the inspected panel width, the Copper IACS profile name is clipped at the
right edge of the inspector. The aluminum profile name is longer and is likely
to clip as well. The profile range and units are readable.

**Acceptance criteria**

- Long material names wrap or truncate with an accessible full-value affordance.
- Inspector labels and values remain separate and readable at 1280×800 and
  narrow panel widths.
- Profile range, units, and provisional status remain visible when a name wraps.

### P2 — Add a camera orientation cue

The viewport contains a small, unlabeled colored axis cross. After orbiting, a
user can see the axes move but cannot identify which one is X, Y, or Z without
remembering the hard-coded colors.

**Acceptance criteria**

- Show a compact X/Y/Z orientation gizmo that updates with camera orbit.
- Use stable, distinguishable colors and readable labels at high DPI.
- Keep the cue explicitly view-oriented; do not imply physical scale or a
  project coordinate system until one is defined.

### P1 — Verify essential controls without a pointer

The navigation hint lists pointer gestures and Reset view is a styled `div`.
Keyboard navigation, visible focus, and accessible control names were not
verified in this pass.

**Acceptance criteria**

- Tab reaches orbit/pan/zoom alternatives, Reset/Fit, hierarchy rows, and Run.
- Focus is visible; Enter/Space activates buttons and keyboard alternatives
  provide camera navigation.
- Controls have accessible names and state, and a keyboard-only smoke test is
  recorded on the actual workbench window.

## Existing backlog items confirmed

This review does not duplicate the existing tasks for object picking, project
geometry, editable properties, plotting, the energy ledger, result identity,
Wayland/high-DPI checks, or project save state. The implementation tasks are
listed in [the prioritized backlog](backlog.md).
