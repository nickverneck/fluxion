# Workbench UX review — round 5

Date: 2026-11-28. Fresh X11/i3 run of `prototypes/workbench-ui` on the 3840×2160 display, built and launched with `./prototypes/workbench-ui/run.sh` (Rust 1.97.1). This pass followed the depth-cue fix and focused on the orientation widget and its camera interactions.

## Checks performed

- Inspected the workbench at 1000×700 and 1256×756 client sizes. The i3 outer rectangles were 1004×704 and 1260×760 respectively. The complete orientation widget remained inside the viewport at both sizes; neither heading, legend, colored axis, origin ring, nor any snap button clipped or overlapped the viewport controls or status strip.
- Clicked all six signed snap buttons at both client sizes. Each produced the corresponding canonical camera-side view. The snap grid stayed in a fixed position as the camera changed. In each aligned view, the toward-camera filled cue and away-camera hollow cue are easy to distinguish. The shared white origin ring remains visible over the cue, and the other two colored stems and arrowheads remain visible. `CAMERA AXES` and `SNAP VIEW` are fully readable and visually separate; the +X/+Y/+Z color legend is legible.
- At both sizes, left-drag orbit rotated the scene and projected triad together, while the snap controls stayed fixed. Middle/right-drag pan moved the camera target, and wheel input zoomed the scene. Fit/Reset remained separate from the widget and usable after the camera gestures.
- At 1256×756, clicked the Battery row, pressed Tab six times to focus +X, and confirmed its white focus outline. Enter activated +X; Tab moved to −X; Space activated −X; Shift+Tab returned to +X. The scene changed orientation on activation and the focus indicator remained visible.
- No viewport error overlay appeared during the run. This pass checked presentation and interaction, not physics output.

## Finding

No new UX follow-up task was identified for the projected triad or snap controls. The depth cues and arrowheads read clearly in all six canonical views and oblique views at both tested sizes. P1 backlog items #19 and #21 were left unchanged for coordinator review.

## Evidence

Screenshots are temporary files under the ignored `target/workbench-ui/` directory:

- `critic-r5-1000-widget-snaps-zoom.png` — all six depth cues at the minimum client size.
- `critic-r5-1000-camera-gestures-montage.png` — orbit, pan, and zoom at the minimum size.
- `critic-r5-1256x756-client-snaps.png` — all six snaps at the larger exact client size.
- `critic-r5-1256x756-client-keyboard-focus-zoom.png` — visible keyboard focus outline on +X.
- `critic-r5-1256x756-client-gestures.png` — orbit, pan, and zoom at the larger size.

## Limits

This was an X11-only review. Wayland, screen-reader behavior, high-DPI/display-scale transitions, non-Linux platforms, viewport picking, and GPU-error fault injection were not tested. The scene remains illustrative and is not generated from physical geometry.
