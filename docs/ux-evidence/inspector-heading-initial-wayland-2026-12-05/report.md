# Native Wayland retest: pinned Properties heading

**Date:** 2026-12-05 (America/New_York)
**App:** current ElectroCAD Workbench prototype, native Wayland (`xwayland=false`)
**Compositor/display:** Hyprland 0.57.2, HDMI-A-1 3840×2160 at 30 Hz, scale 1
**Input:** synthetic pointer events dispatched with Hyprland Lua (`cursor.move` and `send_key_state`, left button `mouse:272`). No physical mouse/trackpad was used.

## Result

The selected-role title is fixed in the Properties header, and it does not overlap the scroll controls. However, it does not meet the readable-heading acceptance at the compact 1000×700 size: Battery, Outbound, Return, and Load all render as only `...` in the title slot. At 1256×756, Battery, Return, and Load are readable, but Outbound is truncated to `Outbound...`. This is a live layout defect despite the TestPlatform non-overlap bounds passing.

The selection changes below occurred while Properties was already at its lower scroll position, rather than selecting first and only then scrolling. The heading stayed fixed, while the scope/parameter body remained reachable by scrolling.

| Client | Role selected while already scrolled | Visible role heading | Evidence |
|---|---|---|---|
| 1000×700 | Outbound | `...` | `02-outbound-selected-1000x700.png`, `03-outbound-bottom-1000x700.png`, `12-outbound-resized-1000x700.png` |
| 1000×700 | Return | `...` | `04-return-selected-while-scrolled-1000x700.png` |
| 1000×700 | Load | `...` | `14-load-while-scrolled-1000x700.png` |
| 1000×700 | Battery | `...` | `15-battery-while-scrolled-1000x700.png` |
| 1256×756 | Return | `Return wire` | `05-current-1256x756.png` |
| 1256×756 | Battery | `Battery` | `07-battery-while-scrolled-1256x756.png` |
| 1256×756 | Load | `Load` | `09-load-while-scrolled-1256x756.png` |
| 1256×756 | Outbound | `Outbound...` | `11-outbound-while-scrolled-1256x756.png` |

The Properties scroll controls remained visible and separate from the title in all captures. The built-in demo has no saved route-point context, so this live pass does not verify title spacing against that pinned context; the implementation's TestPlatform test exercises route-context spacing. Fields and model-assumption content remained reachable/visible below the title at the scroll positions captured. No project values were edited or saved and no simulation was run.

## Sequence and setup

The Workbench was launched from `./prototypes/workbench-ui/run.sh`, moved to workspace 3 at global logical origin `(100,100)`, and tested at client sizes 1000×700 and 1256×756. It was returned to 1000×700 before closing. `input-log.txt` lists pointer coordinates, click order, screenshots, and size changes. Client metadata is retained in `client-*.json`, `clients-*.json`, and the desktop snapshots. `clients-1256x756.json` records the compositor position immediately after resize (before the explicit move); the corrected `(100,100)` position and exact size are documented in `window-geometry-correction.json` and `input-log.txt`.

The click at `(270,434)` at 1256×756 did not select Battery and is not counted; the effective pinned Battery click was `(296,434)`. A first resize capture before moving the enlarged client back to `(100,100)` is excluded; `05-current-1256x756.png` and subsequent 1256 captures use the verified `(100,100)` client origin. This corrected capture is reflected in the client metadata and log.

## Cleanup

The Workbench was closed with SIGINT without saving. Verification shows the original desktop restored: workspace 1 active; cursor `(1561,782)`; HDMI-A-1 3840×2160 at 30 Hz and scale 1; only the original Ghostty client remains. See `monitor-before.json`, `monitor-after.json`, `clients-before.json`, `clients-after.json`, `workspaces-before.json`, `workspaces-after.json`, `cursor-before.txt`, and `cursor-after.txt`.
