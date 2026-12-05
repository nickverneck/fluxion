# Fresh Workbench UX critique — Round 44

Date: 2026-12-05 (America/New_York)

## Environment and workflow

Reviewed commit `4c22d7e` on native Wayland under Hyprland 0.57.2, HDMI-A-1 at 3840×2160/30 Hz and scale 1. The Workbench reported `xwayland=false`, app ID `com.electrocad.workbench`, and the project-aware title. I floated it at `(100,100)` and used both 1000×700 and 1256×756 client sizes. Pointer input was compositor-injected; no physical mouse or trackpad was available.

The walkthrough opened the saved 70-point routed-project fixture through the visible Path field, selected the Outbound route, measured P1→P70, switched the camera to +X and back to the default view, ran a disposable Run Until target of 3 s, inspected plots and the energy ledger, and resized the Results view to 1256×756. The run completed at `t = 3.000 s` with three reports and a displayed residual of `1.046524e-13 J`. No design parameter or project file was saved.

## Finding

### P2 — Route measurement leaves part of its result below the Properties viewport

At 1000×700, after entering target point 70 and activating **Measure**, the Outbound result card showed the P1→P70 chord distance (≈17.2638 m), but its centerline path distance (≈17.934 m) remained below the visible Properties viewport. One press of the pinned Properties scroll-down control revealed the complete card. [Measurement immediately after action](live/09-measure-p1-p70-1000x700.png) · [after scrolling Properties](live/10-measurement-result-visible-1000x700.png).

**Recommended task:** after a route measurement, scroll the result card into view or place it where both chord and path values fit in the visible Properties area. Preserve the selected route point, camera, project geometry, run result, and inspector focus.

**Acceptance check:** at 1000×700 and 1256×756, start with the Properties inspector at the top, measure Outbound P1→P70, and confirm the complete result heading, chord distance, and centerline path distance are visible without manual scrolling. Verify the model, camera, selection, run result, and focus are unchanged.

## Other observations

- The selected-route card retained `Saved · Outbound · P1/70` and exact saved coordinates while the inspector scrolled. The route centerlines were explicitly labeled as metric and the viewport stated that component poses, terminal locations, and conductor solids were absent.
- The native +X camera control changed the view while keeping Outbound selected. Reset restored the default perspective.
- The 3 s Results page displayed current, voltage, and wire-temperature plots with units and sample navigation. Scrolling exposed the energy ledger and the explicit `NO LIMIT` residual-tolerance state. The 1256×756 layout kept the sample controls, residual/tolerance panel, simulation status, and final values visible.
- A screen-reader pass was not available: Orca is not installed, and the running Workbench did not appear in the AT-SPI application tree. This does not establish an accessibility defect or pass.

## Cleanup and limits

The Workbench was stopped without saving. The temporary `/tmp/route.json` symlink was removed. Cleanup checks show only the original Ghostty client on workspace 1, cursor restored to `(970,1080)`, and HDMI-A-1 at 3840×2160/30 Hz, scale 1. The run and fixture state existed only in the Workbench process and were discarded.

This review is a brief UI workflow critique, not a review of physical-model accuracy, an hour-long simulation, high-DPI behavior, or human-input behavior. `live/` contains the screenshots, Hyprland input log, client/monitor snapshots, and the repeatable input driver. The manifest covers all archived files except itself.
