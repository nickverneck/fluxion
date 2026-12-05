# Fresh fractional-scale Workbench UX critique

**Date:** 2026-12-04
**Environment:** Hyprland 0.57.2, native Wayland, HDMI-A-1 3840×2160 at 30 Hz, temporary scale 1.25.
**Client:** rebuilt `electrocad-workbench-prototype`, `xwayland: false`.

## Walkthrough

I opened the default geometry-free 48 V discharge model at 1000×700 logical pixels, then resized the same client to 1256×756. The client stayed at `(100,100)` after repositioning. `grim` captures measured 1250×875 and 1570×945 physical pixels, respectively.

At both sizes, I switched between Design and Library, selected Outbound wire in the hierarchy, and selected Battery by clicking its 3D mesh. The inspector and 3D highlight followed the hierarchy selection. At 1000×700 I opened View controls, applied +X, and used the Properties down controls to reach the model assumptions. At 1256×756 I used Reset view, repeated a mesh pick, and used the Properties up controls to return to the selection heading. Left-drag orbit changed the camera at each size.

The main viewport, top controls, side panels, and simulation summary remained visible. Text and buttons stayed legible in the captures; I saw no scale-specific layout break.

## Reproduced follow-up

The Library panel content exceeds its visible height at both sizes. At 1000×700, the lower component card continues below the panel. At 1256×756, the lower portion of the Battery card is above the visible area while the Conductor card is visible. The screenshots show no Library-specific scrollbar or Up/Down controls. This is an affordance/reachability question, not a confirmed inability to scroll: Hyprland's synthetic `mouse:5` shortcut was rejected as an invalid mouse button, and no physical wheel or trackpad was available, so Library scroll delivery and access to its final content remain unverified.

This matches the existing P2 #8 follow-up. Suggested acceptance criterion: keep an obvious scroll cue visible when Library content overflows, and verify that the final card is reachable at both client sizes while the camera and role selection remain unchanged. Do not create a duplicate backlog item.

## Limits

- Pointer actions were synthesized through Hyprland Lua; no physical pointer or wheel/trackpad input was used.
- I did not edit any property, save a project, or start a simulation.
- I did not test screen-reader output, project dialogs, or the full keyboard traversal. The temporary Tab probe did not yield a reliable conclusion.
- The monitor stayed at scale 1.25 during the run. This does not check a live monitor-scale change.

## Restoration

I stopped the test Workbench with Ctrl-C and restored HDMI-A-1 to 3840×2160@30, scale 1. Hyprland reports workspace 1 and cursor `(1561,782)`, matching [the saved baseline](workspace-before.json) and [cursor-before.txt](cursor-before.txt). Only the original Ghostty client remains on workspace 1.

## Captures

See [synthetic input log](input-log.txt) and [SHA-256 manifest](sha256sums.txt).

### 1000×700 logical / 1250×875 physical

- [Initial view](01-initial-1000x700.png)
- [Library overflow before settling](02-library-1000x700.png) and [settled Library view](03-library-tab-1000x700-settled.png)
- [Design view](05-design-1000x700.png), [Outbound wire selected](06-outbound-selected-1000x700.png), and [Battery selected from the viewport](07-viewport-pick-1000x700.png)
- [Camera before](08-camera-before-1000x700.png) and [after orbit](09-camera-after-1000x700.png)
- [View controls](10-view-controls-1000x700.png), [+X snap](11-view-snap-1000x700.png), [Properties scroll](12-properties-scroll-down-1000x700.png), and [lower assumptions](13-properties-scroll-bottom-1000x700.png)

### 1256×756 logical / 1570×945 physical

- [Initial view](14-initial-1256x756.png) and [Library overflow](15-library-1256x756.png)
- [Outbound selection and inspector](16-outbound-properties-1256x756.png), [Reset view](17-reset-view-1256x756.png), and [Battery picked from the viewport](18-viewport-pick-1256x756.png)
- [Camera before](19-camera-before-1256x756.png) and [after orbit](20-camera-after-1256x756.png)
- [Properties scroll up](21-properties-scroll-up-1256x756.png) and [selection heading restored](24-properties-top-max-1256x756.png)
