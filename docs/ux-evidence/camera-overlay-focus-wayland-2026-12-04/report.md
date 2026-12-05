# Camera overlay keyboard-focus check

**Result:** a pointer click on a camera snap transfers AT-SPI focus from the previously focused Battery TreeItem to the activated snap button; Battery remains selected. This is focus transfer to the invoked control, not focus loss. The pointer-focused +X/+Y button has a normal colored border but no clearly distinct focus ring in the captures. A Tab-focused −Y button shows a distinct visible ring.

## Runs

- Native Wayland Workbench (`xwayland=false`), Hyprland, HDMI-A-1 at 3840×2160, 30 Hz, scale 1. Window at logical (100,100).
- **1000×700:** Battery TreeItem was focused and selected immediately before the synthetic +X click. Afterwards the camera was in the +X view, Battery remained selected, and AT-SPI focus moved to “View from positive X side.” The pointer-focused button has a normal colored border but no clearly distinct focus ring in the capture. Evidence: `02-overlay-open-battery-focused-1000x700.png`, `03-after-plus-x-click-1000x700.png`, `tree-open-1000.json`, `tree-after-plus-x-1000.json`.
- **1256×756 (definitive repeat):** Battery TreeItem was focused and selected immediately before the synthetic +Y click. Afterwards the camera showed the top view, Battery remained selected, and focus moved to “View from positive Y side.” One Tab moved focus to “View from negative Y side,” whose distinct focus ring is visible. Evidence: `09-repeat-battery-focused-preclick-1256x756.png`, `10-repeat-after-positive-y-click-1256x756.png`, `11-repeat-after-tab-1256x756.png`, and the matching `tree-repeat-*.json` captures. These three PNGs are full-monitor 3840×2160 captures; the app window within them is 1256×756. The 1000×700 PNGs are client-sized captures.

AT-SPI was available after temporarily enabling `org.a11y.Status.IsEnabled`; the node names and focus states were readable. `toolkit-accessibility` was also enabled for the session, while the screen-reader preference remained false. No project was edited or saved and no simulation was run. One exploratory 1256 pass first clicked 100 px left of +Y and focused the viewport; that sequence was discarded and the definitive repeat above began with a fresh launch and verified Battery focus immediately before the click. The screenshot and metadata hashes are in `SHA256SUMS.txt`.

## Restoration

Closed the Workbench and returned to workspace 1. Verified HDMI-A-1 at 3840×2160@30, scale 1; cursor at (1561,782); only Ghostty on workspace 1. Restored and verified `toolkit-accessibility=false`, `screen-reader-enabled=false`, and `org.a11y.Status.IsEnabled=false`.
