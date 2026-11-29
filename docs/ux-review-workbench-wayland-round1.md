# Native Wayland workbench review — round 1

**Date:** 2026-11-29  
**Scope:** independent live review of the GPUI workbench's direct-wgpu viewport under Hyprland. No application source was changed.

## Setup and identity

- Host session: Hyprland 0.57.2, monitor `HDMI-A-1` (BBY INSIGNIA-TV), 3840×2160 at scale 1 and 30 Hz.
- Process: PID 1530, `target/workbench-ui/debug/electrocad-workbench-prototype`.
- Surface: Hyprland client address `0x55b8a30dcaf0`, workspace 1, `xwayland=false`. The process environment contained `WAYLAND_DISPLAY=wayland-1`; `DISPLAY` was unset.
- GPU: RTX 3080. `nvidia-smi` listed PID 1530; its sample at the end of the review reported 116 MiB. This is runtime/device evidence, not a frame-time or GPU-pass benchmark.
- The application had been launched before this review. I focused its surface directly and used compositor-delivered key events; workspace 2, containing the user's Chrome window, was not targeted.

## Checks and results

1. **1600×1000 resize:** Floated the app at `[200, 100]`, resized it to 1600×1000, and captured the full surface. Hyprland reported that exact geometry. The wgpu viewport redrew with its grid, loop, battery, load, orientation gizmo, and surrounding workbench panels visible. The viewport remained labeled “not to scale” and “no field data.”
2. **Keyboard camera snap:** Tab and Shift+Tab moved a visible white focus outline through the snap-view controls. With `+X` focused, Space activated it. The camera changed to the +X view: the circuit rendered edge-on above the perspective grid and the gizmo showed the +X camera direction. No design or simulation state was changed.
3. **1000×700 resize:** Resized the same surface to 1000×700 and captured it again. Hyprland reported 1000×700; the viewport redrew in the compact layout and kept the scene and snap controls visible. The project hierarchy advertises scrolling, and the right properties panel continues below the captured viewport; no broken or frozen surface was observed.
4. **Restoration:** Disabled floating mode. The client returned to its prior tiled geometry `[1927, 22]`, 1891×2116 on workspace 1. Hyprland was returned to workspace 2, with the user's Chrome window active.

### Captures

The captures are compositor screenshots cropped to the ElectroCAD client surface.

![Workbench at 1600×1000 before the camera snap](ux-evidence/wayland-round1/viewport-1600x1000.png)

![Keyboard-focused +X snap after Space activation](ux-evidence/wayland-round1/keyboard-plus-x.png)

![Workbench after resizing to 1000×700](ux-evidence/wayland-round1/viewport-1000x700.png)

## UX findings and remaining checks

- The same-device viewport remained visibly rendered at both tested window sizes. The native surface accepted keyboard events without Xwayland, and the snap button's focus indicator was visible.
- No resize-related blank frame or persistent redraw failure appeared in these captures. This was a manual spot check, not a continuous-resize, latency, or frame-pacing measurement.
- The 1000×700 layout keeps the viewport and camera controls usable, while hierarchy and properties content require scrolling. The viewport content remains an illustrative reduced-order scene and explicitly says it is not to scale and has no field data.
- This monitor was tested at scale 1 only. High-DPI/scale transitions, object picking, sustained frame pacing, and GPUI release/license approval remain unverified. This review does not establish production readiness.

**Result:** Native Wayland rendering, two viewport resize sizes, and keyboard activation of a camera snap passed this live manual check. Keep P1 #4 open for the remaining checks above and the GPUI release/license review.
