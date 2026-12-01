# Native Wayland camera-overlay control check

Date: 2026-12-01

## Setup

- Hyprland 0.57.2, native Wayland (`xwayland=false`), 3840×2160 output at scale 1.
- Disposable workbench on workspace 4 at 1000×700. Outbound wire was selected before testing the camera controls.
- No project was saved, geometry was not edited, and no simulation was run.

## 1000×700 results

- The View controls toggle opened the camera/snap panel. The hierarchy still showed Outbound selected. See [initial](1000-initial.png), [Outbound selection](1000-outbound-selected.png), and [controls open](1000-controls-open.png).
- Each of the six snap buttons changed the scene to its corresponding axis view. The view-control panel remained in place and Outbound stayed selected in each capture: [+X](1000-plus-x.png), [−X](1000-minus-x.png), [+Y](1000-plus-y.png), [−Y](1000-minus-y.png), [+Z](1000-plus-z.png), [−Z](1000-minus-z.png). This indicates the tested overlay clicks reached the controls without an observed canvas selection change.
- After snapping to −Z, clicking Fit scene produced a capture identical to the pre-click −Z image, with Outbound still selected. No visible framing change was established; the result is inconclusive because the camera may already have been fit. See [before](1000-minus-z.png) and [after](1000-fit-after-minus-z.png).
- Clicking Reset view after −Z restored the default perspective while Outbound remained selected. See [reset result](1000-reset-after-minus-z.png).

## Wide-size limitation

I resized the disposable window to 1256×756, but the workbench process exited with status 143 during a synthetic-pointer attempt. A later capture showed only the wallpaper, so I removed it and make no 1256×756 control or pick-through claim. The View controls toggle, Fit, Reset, and all six snaps remain unverified at that size.

The app is closed and focus returned to workspace 1. This is a bounded control check, not general proof that every overlay blocks canvas input.
