# Workbench Wayland camera controls, round 3

## Environment

- Hyprland native Wayland, workspace 3, 3840×2160 display at scale 1.
- ElectroCAD workbench client size: 1000×700.
- Rebuilt workbench executable was verified by process path and PID before input.
- The test closed only its workbench process and restored workspace 2. Chrome and Ghostty stayed on their original workspaces and positions.

## Results

| Interaction | Result | Evidence |
|---|---|---|
| +X snap | Pass; scene switches from oblique to end-on +X | [Initial view](ux-evidence/workbench-wayland-controls-round3/initial.png) → [after +X](ux-evidence/workbench-wayland-controls-round3/snapx.png) |
| Reset | Pass; restores the initial oblique view | [After reset](ux-evidence/workbench-wayland-controls-round3/reset.png) |
| Wheel zoom | Pass; scene scale visibly increases | [After zoom](ux-evidence/workbench-wayland-controls-round3/wheel-zoom.png) |
| Left drag orbit | Pass; camera changes while Battery remains selected | [After orbit](ux-evidence/workbench-wayland-controls-round3/orbit.png) |
| Middle drag pan | Pass; scene translates while Battery remains selected | [After pan](ux-evidence/workbench-wayland-controls-round3/middle-pan.png) |
| Click +X control while Outbound is selected | Pass; camera changes and Outbound remains selected, so the control does not pick through to the scene | [Before](ux-evidence/workbench-wayland-controls-round3/outbound-before-overlay-click.png) → [after](ux-evidence/workbench-wayland-controls-round3/outbound-after-overlay-click.png) |

The fixed orientation/snap widget covers a sizable area in the lower-right of the viewport and overlies scene geometry. A compact, collapsible, or relocatable presentation should preserve camera access while revealing more of the model; track this under P2 workbench UX follow-up.

Right-button pan, drag continuation/release outside the canvas, error-banner occlusion, and a second window size were not tested in this round. The geometry remains illustrative and not to scale.
