# Native Wayland held-error banner input and recovery

Date: 2026-12-04

## Scope and setup

Hyprland 0.57.2 on native Wayland (`xwayland=false`), HDMI-A-1 at 3840×2160 and scale 1, NVIDIA GeForce RTX 3080. The disposable debug workbench used the default project and was floated at `(100,100)` with a 1000×700 client size. No project was saved.

The app ran with `ELECTROCAD_VIEWPORT_FAULT=init-once` and `ELECTROCAD_VIEWPORT_FAULT_HOLD_MS=10000`. Its log records the injected initialization error at 894×577 px and later recovery after a successful draw. The banner-input pair was captured at 21:29:47.689 and 21:29:48.227 local time, before recovery; the recovery line was observed at 21:29:57.133 as recorded in the input log. The captured click therefore happened while the injected error was still visible.

All pointer events were compositor-injected through Hyprland Lua. No physical pointer, screen reader, high-DPI scale, or real device-loss event was tested. Exact event coordinates and times are in the [input log](input-log.txt); SHA-256 values are in [capture-sha256.txt](capture-sha256.txt).

## Held banner input

The before and after captures both show the full `Viewport unavailable` banner and Battery still selected in the hierarchy and Properties pane. The injected left-button press/release at global `(600,265)` landed inside the visible banner. The paired 1000×700 images differ at 12 pixels, with no visible selection change: the banner remained and selection stayed on Battery. Because the viewport was unavailable, camera orientation beneath or around the banner could not be independently observed. This is one point and one failure state; it does not establish general input suppression, focus behavior, or other overlay combinations.

- [Banner before input](banner-before-click.png)
- [Banner after input](banner-after-click.png)
- [App fault and recovery log](app.log)

## Recovered input

After the log recorded recovery, the viewport rendered the illustrative circuit scene again. Synthetic pointer input then verified:

- Clicking **View controls** opened the camera overlay.
- Clicking **+X** changed the camera to the positive-X side view while Battery remained selected.
- Clicking **Reset view** returned to the default perspective.
- Clicking the visible Load mesh changed selection from Battery to Load in the hierarchy and Properties pane.

The paired camera-control and Load-pick captures show the changes after the UI had time to repaint. They establish these actions work after this injected one-shot failure at 1000×700. They do not validate physical pointer behavior or broader picking accuracy.

| State | Evidence |
|---|---|
| Scene restored, Battery selected | [After recovery](post-recovery.png) |
| View controls collapsed → open | [Before](recovered-before-camera-toggle.png) · [After](recovered-camera-controls-open.png) |
| Default view → +X, Battery still selected | [After +X](recovered-after-positive-x.png) |
| Battery selected → Load selected by canvas hit | [Before](recovered-before-load-pick.png) · [After](recovered-after-load-pick.png) |

## Limits

This is one 1000×700 synthetic-input pass against an application-level initialization fault. It does not cover real GPU device loss, physical mouse/trackpad input, keyboard focus retention, screen-reader speech, high-DPI/fractional scaling, metric/routed overlays, or the rest of P1 #4's release, picking, and display-pacing requirements. P1 #4 remains open.
