# Viewport error banner — native Wayland critic

**Date:** 2026-12-04  
**Scope:** Visual failure and recovery review at 1000×700 and 1256×756, plus native AT-SPI status-name inspection and a recovered camera-control action.

## Environment and method

- Hyprland 0.57.2 on native Wayland (`xwayland=false`), NVIDIA GeForce RTX 3080, 3840×2160 monitor at scale 1.
- Launched separate debug workbench instances on workspace 4 with `ELECTROCAD_VIEWPORT_FAULT=init-once` and `ELECTROCAD_VIEWPORT_FAULT_HOLD_MS=10000`. Floated and resized each test window to the target size while the failure was held, then captured the banner and its automatic recovery.
- The injected first draw reported **894×577 px** before the window was resized. The visible overlay was then inspected at the requested 1000×700 and 1256×756 window sizes. This verifies layout at both target sizes; the injected error itself was not first raised at those exact dimensions.
- Native screenshots were captured with `grim` and cropped to each workbench window. The protected user window, PID 259162 on workspace 3 at 1256×756, was not moved, resized, or closed.
- The session-bus `org.a11y.Status.IsEnabled` property started `false`; it was temporarily set to `true` for AccessKit inspection and restored to `false` afterward. `toolkit-accessibility` started `true`; it was restored to `true` after the AT-SPI session. `screen-reader-enabled` remained `false`. No screen-reader speech was tested.

## Failure state

At both sizes, the banner stayed entirely inside the viewport, wrapped the diagnostic onto two readable lines, sat below the viewport status badge, and did not cover the Fit/Reset camera controls. The full text remained legible, and the camera controls and viewport gesture hint remained visible.

The screenshots show the same full diagnostic at both sizes:

> Viewport unavailable: Injected one-shot initialization failure at 894×577 px (ELECTROCAD_VIEWPORT_FAULT=init-once)

Native AT-SPI exposed the overlay as role **`status bar`** with the full accessible name:

> Viewport unavailable: Injected one-shot initialization failure at 894×577 px (ELECTROCAD_VIEWPORT_FAULT=init-once)

The TestPlatform accessibility tree had not been available; the native tree confirms the role and name. There was no Orca or other screen-reader speech review.

## Recovery and input

At 1000×700, the held banner disappeared and the illustrative scene rendered again after the hold expired.

At 1256×756, the banner also disappeared and the scene rendered again. An early capture immediately after expiry showed a temporarily blank canvas with no banner; a later capture, about five seconds afterward, showed the full scene. This brief blank interval is a follow-up observation: confirm whether it is a transient capture between frames or a recovery-state delay, and consider keeping a visible recovery indication until the first successful post-failure draw is on screen.

After recovery, native AT-SPI activated **Show camera view controls**, then **View from positive X side**; both actions returned success and the viewport changed to the corresponding side view. **Reset camera to default view** was activated before closing the test window. This confirms the recovered camera-control action path; it does not constitute physical mouse or trackpad input.

## Evidence

- [1000×700 failure](screenshots/1000x700-failure.png)
- [1000×700 recovered scene](screenshots/1000x700-recovery.png)
- [1256×756 failure](screenshots/1256x756-failure.png)
- [1256×756 recovered scene](screenshots/1256x756-recovery.png)
- [1256×756 recovered positive-X view after AT-SPI action](screenshots/1256x756-recovered-input.png)

## Cleanup and limits

The dedicated workbench windows were closed, workspace 2 was restored as active, and the original PID 259162 remained on workspace 3 at its original position and size. `org.a11y.Status.IsEnabled` was restored to `false`. Camera state changes were confined to the temporary test process and reset before it closed.

The fault was an application-level one-shot initialization injection; this review confirms visible overlay and later rendering recovery on the RTX 3080 but does not establish recovery from a real device-loss event. Physical pointer, mouse-wheel, and trackpad recovery input were not tested. A brief blank capture after the 1256×756 banner cleared remains to be checked.
