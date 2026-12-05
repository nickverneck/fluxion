# Independent AT-SPI evidence review

**Date:** 2026-12-04
**Scope:** read-only review of focus snapshots, screenshot dimensions/hashes, and restored accessibility/compositor state.

## Findings

- All listed screenshot hashes verify.
- At both sizes, Battery is focused and selected immediately before the valid snap click. After the click, Battery remains selected and AT-SPI focus transfers to the activated +X/+Y control.
- The pointer-focused snap control does not show a clearly distinct focus ring in the captures. The 1256×756 Tab-focused −Y control does show a distinct ring; the tree confirms Tab moved focus from +Y to −Y.
- Use `09-repeat-battery-focused-preclick-1256x756.png`, `10-repeat-after-positive-y-click-1256x756.png`, and `11-repeat-after-tab-1256x756.png` for the definitive 1256×756 claim. These are full-monitor 3840×2160 captures of a 1256×756 client window. The 1000×700 captures are client-sized.
- Restoration matches baseline: toolkit accessibility, screen-reader preference, and AT-SPI status are all false; HDMI-A-1 is 3840×2160 at 30 Hz, scale 1; workspace 1 and cursor `(1561, 782)` are restored.

This verifies activation-to-control focus transfer and sequential Tab movement through the tested snap controls. It does not establish that Battery retains keyboard focus after clicking another action, nor does it validate spoken screen-reader output.
