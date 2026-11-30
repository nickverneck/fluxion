# Round 42 — viewport error placement independent UX retest

Date: 2026-11-30

## Environment and scope

The prototype ran as a native Wayland client under Hyprland 0.57.2 on
`HDMI-A-1` at 3840×2160, scale 1 (`xwayland=false`). The same workspace-3
client was checked at 1000×700 and 1256×756 logical sizes. Workspace 1's
Ghostty and workspace 2's two Chrome windows remained intact; workspace 2 was
restored after testing. No project was saved and no simulation was run.

This retest independently follows the root screenshot review that found the
Round 41 bottom banner covering the lower camera-snap controls. The Round 41
critic did not report that overlap.

## Error placement and recovery

- At 1000×700, `ELECTROCAD_VIEWPORT_FAULT=init-once` showed the orange
  initialization diagnostic below the viewport badge. Fit/Reset stayed above
  it, and the full camera orientation/snap widget stayed visible below it.
- At 1256×756, `ELECTROCAD_VIEWPORT_FAULT=draw-once` showed the draw diagnostic
  in the same location. The message remained inside the preview and did not
  overlap the orientation widget, Fit/Reset, side panels, or simulation bar.
- For both modes, the diagnostic included the operation and render-target
  dimensions (894×577 px in this native scale-1 session). The filtered status
  logs each contain one injected-failure line and one successful-recovery
  line. Cropped follow-up captures show the real illustrative scene and all
  preview controls restored.

The moved banner resolves the overlap identified in the root screenshot
review. I found no remaining placement blocker at either window size.

## Limits

The compositor and GPUI client were at scale 1. This does not validate
fractional Wayland scaling, picking, or frame pacing. The view is the existing
illustrative scene, not a simulation result.

## Evidence

These are crops of the preview and its adjacent property edge, sized to retain
the error message, Fit/Reset buttons, and the camera widget.

- 1000×700 initialization failure and recovery: [error](ux-evidence/workbench-round42-error-placement/1000-init-error.png), [recovered viewport](ux-evidence/workbench-round42-error-placement/1000-init-recovered.png), [status log](ux-evidence/workbench-round42-error-placement/1000-init-status-log.txt).
- 1256×756 draw failure and recovery: [error](ux-evidence/workbench-round42-error-placement/1256-draw-error.png), [recovered viewport](ux-evidence/workbench-round42-error-placement/1256-draw-recovered.png), [status log](ux-evidence/workbench-round42-error-placement/1256-draw-status-log.txt), [Hyprland client geometry](ux-evidence/workbench-round42-error-placement/1256-client-geometry.tsv).
