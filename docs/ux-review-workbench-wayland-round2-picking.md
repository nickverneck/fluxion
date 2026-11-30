# Workbench Wayland picker review, round 2

## Environment

- Hyprland native Wayland, workspace 3, 3840×2160 display at scale 1.
- ElectroCAD workbench client size: 1000×700.
- Executable: `prototypes/workbench-ui/target/debug/electrocad-workbench-prototype`, rebuilt from the current source before launch.
- The application process was verified on workspace 3. The test ended by closing only that process and returning to workspace 2; Chrome and Ghostty remained on their original workspaces and positions.

## Interaction results

The hierarchy selected Outbound. A direct click on the visible Battery mesh changed both the inspector selection and the viewport highlight to Battery. The checker selected Return in the hierarchy, then clicked the visible Load mesh; both the inspector and viewport highlight changed to Load. A click on empty canvas preserved Load.

| Check | Result | Evidence |
|---|---|---|
| Outbound selected before Battery hit | Pass | [Outbound before Battery](ux-evidence/workbench-wayland-picker-round2/outbound-selected-before-battery.png) |
| Battery mesh click updates inspector and highlight | Pass | [Battery direct hit](ux-evidence/workbench-wayland-picker-round2/battery-direct-hit.png) |
| Return selected before Load hit | Pass | [Return before Load](ux-evidence/workbench-wayland-picker-round2/return-selected-before-load.png) |
| Load mesh click updates inspector and highlight | Pass | [Load direct hit](ux-evidence/workbench-wayland-picker-round2/load-direct-hit.png) |
| Empty-canvas click preserves Load | Pass | [Blank click](ux-evidence/workbench-wayland-picker-round2/blank-click-preserves-load.png) |

This confirms event delivery and selection repaint for direct Battery and Load hits on the current executable. The CPU tests cover all four fixed role meshes. Direct Outbound/Return mesh clicks, orbit/pan gestures, snap controls, zoom, viewport overlays, high-DPI transitions, and display pacing were not tested in this round. The scene is still explicitly illustrative and not to scale; this is not physical geometry or SI measurement validation.
