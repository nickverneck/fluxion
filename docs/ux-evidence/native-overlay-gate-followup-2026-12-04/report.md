# Native Wayland overlay gate follow-up

**Date:** 2026-12-04
**Environment:** Hyprland 0.57.2, native Wayland (`xwayland: false`), HDMI-A-1 3840×2160 at 30 Hz and scale 1.
**Input:** synthetic Hyprland Lua pointer events only. No project values were edited, no project was saved, and no simulation was run.

## Verified cases

### Small moved clicks on camera controls

- At 1000×700, a 3 px moved click on +Y changed the camera to the +Y view. Battery remained selected in the paired capture; see `03-before-3px-plus-y-1000x700.png` and `04-after-3px-plus-y-1000x700.png`.
- At 1256×756, a 1 px moved click on +X changed the camera to the +X view. Battery remained selected; see `07-before-1px-plus-x-1256x756.png` and `08-after-1px-plus-x-1256x756.png`.
- This complements the prior matrix report, which has a 1 px +X click at 1000×700 and a 3 px +X click at 1256×756. The current pass adds the inverse sizes; no mesh selection occurred from either camera-control click.

### Small release just outside the viewport

With the camera controls hidden and Battery selected, I pressed near the viewport's right edge, moved 3 px into the gap outside the viewport, released, and moved the cursor off the client before the post-capture:

- 1000×700: `(879,450)` → `(882,450)`, see `11-before-3px-release-outside-1000x700.png` and `12-after-3px-release-outside-1000x700.png`.
- 1256×756: `(1053,400)` → `(1056,400)`, see `09-controls-hidden-1256x756.png` and `10-after-3px-release-outside-1256x756.png`.

Both before/after pairs are pixel-identical (0 differing pixels). Battery remained selected and the camera was unchanged in these captured states. At 1256×756, the recorded start is inside the viewport near its right edge, and the release crosses into the gap; this supports a canvas-started release outside the viewport. At 1000×700, review found the start coordinate maps to the viewport edge or just outside, so this pair does not establish a canvas-started gesture. Neither case tests release outside the application window.

### Routed-project and metric-scale overlays, including resize

I copied the committed V3 fixture `docs/ux-evidence/fresh-workbench-ux-sweep-2026-12-04/live/70-point-outbound-route.json` to `/tmp/electrocad.json`. The app ran with `/tmp` as its working directory, opened the fixture through its existing project path field, and did not save it. The fixture SHA-256 remained unchanged after both app processes closed.

At 1000×700, the routed centerline and `Reference scale · target plane` ruler (5 m) rendered together. Opening the View controls kept the ruler and route visible. A click on the route selected Outbound P1/70 and updated the Properties inspector; see `14-after-route-open-attempt-1000x700.png` through `16-route-point-picked-1000x700.png`.

The same client was resized and repositioned to `(100,100)`, 1256×756. The route, 5 m ruler, camera controls, and Outbound P1/70 inspector remained visible without an observed clipping or selection loss; see `17-route-metric-overlays-resized-1256x756.png`. The client observations are in `client-1256-routed.json`.

## Not verified

- **Held error banner click at 1256×756:** three fault-injection launches were made with `ELECTROCAD_VIEWPORT_FAULT=init-once` and a 10 s hold. The captures available for the attempted clicks show the recovered scene, not a visible banner, and the PTY log records failure followed by successful draw recovery. None is counted as banner-input evidence. See `18`–`21-error-banner-*.png` and `hold-banner-attempts.txt`.
- Application keyboard focus was not measured; visual selection/camera preservation is not a focus-state claim.
- Physical pointer input, trackpad/wheel delivery, release outside the app window, held-gesture resize, and canvas-started subthreshold release over an actionable camera control remain untested.

## Restoration

The Workbench is closed. HDMI-A-1 is restored to 3840×2160 at 30 Hz, scale 1; workspace 1 and cursor `(1561,782)` match the saved baseline. Only the pre-existing Ghostty client remains. The temporary route fixture hash matches its pre-open hash. See `monitor-after.json`, `workspace-after.json`, `cursor-after.txt`, `clients-after.json`, and `fixture-before.sha256`.

## Evidence

The full screenshot and metadata hash list is `sha256sums.txt`. Input coordinates and event order are recorded in `input-log.txt`.
