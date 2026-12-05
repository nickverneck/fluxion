# Native Wayland retest: selected Properties heading

**Date:** 2026-12-05 (America/New_York)
**App:** ElectroCAD Workbench prototype, native Wayland (`xwayland=false`)
**Compositor/display:** Hyprland 0.57.2, HDMI-A-1 3840×2160 at 30 Hz, scale 1
**Input:** synthetic Hyprland Lua pointer events. No physical mouse or trackpad was used.

## Result

The final compact header shows the full selected role name at both target sizes while the Properties body remains scrolled. Battery, Outbound wire, Return wire, and Load were each selected after Properties had already been scrolled to the bottom. The name updated with selection and remained fixed above the body. The compact 1000×700 header omits the visual `Scroll` caption but keeps the Up/Down buttons visible; at 1256×756 the caption and both buttons remain visible.

| Client | Selected while Properties was bottom-scrolled | Heading shown | Capture |
|---|---|---|---|
| 1000×700 | Battery | `Battery` | `02-battery-properties-bottom-1000x700.png` |
| 1000×700 | Outbound | `Outbound wire` | `03-outbound-properties-bottom-1000x700.png` |
| 1000×700 | Return | `Return wire` | `05-return-properties-bottom-1000x700.png` |
| 1000×700 | Load | `Load` | `06-load-properties-bottom-1000x700.png` |
| 1256×756 | Battery | `Battery` | `13-battery-properties-bottom-1256x756.png` |
| 1256×756 | Outbound | `Outbound wire` | `14-outbound-properties-bottom-1256x756.png` |
| 1256×756 | Return | `Return wire` | `16-return-properties-bottom-1256x756.png` |
| 1256×756 | Load | `Load` | `17-load-properties-bottom-1256x756.png` |

Ten clicks on the Properties Down button reached the lower inspector content at each size. In the compact layout the visible caption is absent, but the icon buttons remain operable; the source regression checks their full accessible names. At 1256×756, a click on Up followed by Down also moved and restored the Properties content. The lower property fields/model assumptions remained reachable in the captures. No project values were edited or saved, and no simulation was run.

The built-in V1 demo has no saved route-point context. Thus this live pass could not visually demonstrate title spacing against a routed point summary; the TestPlatform layout regression covers that pinned context.

## Accessibility check

The AT-SPI registry was running. The initial global `toolkit-accessibility` and `screen-reader-enabled` settings were false. I temporarily enabled both and restarted the app, but no Workbench client appeared on the AT-SPI bus; only the registry, desktop portal, and Ghostty were listed. The arrow buttons' live accessible names are therefore **unverified**. The source/TestPlatform checks retain the `Scroll Properties up/down` accessible names. `pyatspi` was unavailable in the active Python environment. Both global settings were restored to false; the full attempt and restoration are recorded in `accessibility-state.txt`.

## Window geometry and input

At 1000×700 the native client was positioned at `(100,100)`. After resizing to 1256×756 Hyprland recentered the window to `(-28,72)`. I moved it back to `(100,100)`, verified the live client geometry as 1256×756, and took all wide captures afterward. The pre-move compositor snapshot is retained as `clients-1256-after-resize-before-move.json`; the correction and capture coordinates are in `window-geometry-correction.json` and `input-log.txt`. An initial malformed Lua move command and two incorrect wide-size scroll-button coordinates failed to change the relevant state; the corrected move and correct 1256 Down-button coordinate were then verified and logged.

## Cleanup

The app was closed without saving. Cleanup verification shows workspace 1, cursor `(1561,782)`, HDMI-A-1 at 3840×2160/30 Hz and scale 1, and the original Ghostty client only. Accessibility settings are restored to their initial false values. See `monitor-after.json`, `workspaces-after.json`, `cursor-after.txt`, `clients-after.json`, and `accessibility-state.txt`.

All evidence file hashes are listed in `sha256-manifest.txt`.
