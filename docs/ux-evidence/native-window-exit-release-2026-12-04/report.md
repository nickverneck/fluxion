# Native Wayland pointer release outside application

Date: 2026-12-04 (local time, America/New_York)

## Setup

- Hyprland 0.57.2, native Wayland client (`xwayland=false`), HDMI-A-1 at 3840×2160, 30 Hz, scale 1.
- Rebuilt/current Workbench launched with `./prototypes/workbench-ui/run.sh` (Rust 1.97.1); process PID 129407, client address `0x556bfafb14f0`.
- App origin was global logical `(100,100)`. `hyprctl clients -j` recorded exact client geometry at each size. Captures are app-client crops from `grim`, with the cursor excluded.
- Pointer events were generated through Hyprland Lua virtual-pointer dispatch (`hl.dsp.cursor.move` and `hl.dsp.send_key_state`, left button `mouse:272`). These are synthetic compositor events, not physical mouse input.
- Default 48 V demo project, Battery initially selected. No project/design values were edited or saved; no simulation ran.
- Exact dispatch chronology, observed cursor positions, and client geometry snapshots are in `input-log.txt` and `client-*.json`. Image hashes are in `sha256-manifest.txt`; pixel comparisons are in `pixel-differences.txt`.

## Canvas-started drag across the full client edge

At both sizes, the pointer began in blank grid inside the 3D viewport, left button went down, the pointer moved to one logical pixel outside the full app client's right edge while still held, and button-up was sent there. The pointer then moved to `(3500,2000)` before the after capture.

| Client | Client bounds | Canvas start (local → global) | Outside move/release (global) | Result |
|---|---|---|---|---|
| 1000×700 | `[100,1100) × [100,800)` | `(200,200)` → `(300,300)` | `(1101,300)`, one pixel beyond right edge | Camera rotated while button remained held outside. Battery remained selected. The post-release image exactly matches the held-outside image. |
| 1256×756 | `[100,1356) × [100,856)` | `(270,200)` → `(370,300)` | `(1357,300)`, one pixel beyond right edge | Camera rotated while button remained held outside. Battery remained selected. The post-release image exactly matches the held-outside image. |

The camera change is visible in the paired captures and localized to the viewport: 1000×700 changed 22,436 of 231,168 viewport pixels between before and held-outside; 1256×756 changed 36,486 of 309,008. For both sizes, held-outside and after-release captures are pixel-identical across the entire client (0 differing pixels). Thus the outside movement continued the canvas drag, and release at the recorded outside coordinate did not produce an additional camera or selection change.

## Below-threshold window-edge case

At each size, a separate gesture began in the blank rightmost margin of the Properties pane, two pixels inside the client edge, moved three logical pixels to one pixel outside the edge, and released. This is below the UI's 4 px drag threshold. It is an app-window-edge case, not a canvas-started gesture.

| Client | Start (app-local → global) | Outside move/release (global) | Result |
|---|---|---|---|
| 1000×700 | `(998,300)` → `(1098,400)` | `(1101,400)` | Before/after client captures are pixel-identical; Battery selection and camera view are unchanged. |
| 1256×756 | `(1254,300)` → `(1354,400)` | `(1357,400)` | Before/after client captures are pixel-identical; Battery selection and camera view are unchanged. |

## Coordinate correction

The first 1256×756 attempt started at app-local `(200,200)`, which lies in the Project pane because the viewport begins at about app-local x=244 in that layout. That attempt is invalid for a canvas-started gesture and is explicitly discarded in `input-log.txt`. The final 1256 captures and results above are from the corrected start at app-local `(270,200)`, 26 px inside the viewport over blank grid.

## Limits

This is synthetic Hyprland pointer input at scale 1; it does not establish physical mouse/trackpad behavior or behavior on another compositor. The low-motion edge case begins in blank Properties-pane margin, not on the canvas. Captures establish visible camera/selection state; they do not inspect application-internal pointer event traces.

## Cleanup

The Workbench process was closed with SIGINT and without saving. Cleanup verification confirms HDMI-A-1 3840×2160@30, scale 1; active workspace 1; cursor `(1561,782)`; only workspace 1; and the original Ghostty client. The monitor geometry/scale and cursor match the recorded baseline. See `cleanup-state.json`.
