# Independent overlay-gate evidence review

**Date:** 2026-12-04
**Scope:** read-only review of the Wayland input log, screenshots, hash manifest, route fixture integrity, and desktop restoration.

## Findings

- All hashes verify. The captured camera-control actions at both sizes change the view while Battery remains selected.
- The 1256×756 outside-release pair is pixel-identical and begins inside the viewport before crossing into the gap. This supports a canvas-started release outside the viewport at that size.
- The 1000×700 pair is also pixel-identical, but its logged start coordinate maps to the viewport edge or just outside. It does not establish a canvas-started gesture at that size.
- The route captures show the target-plane 5 m ruler, camera controls, and Outbound P1/70 inspector after resize. The fixture SHA remained unchanged.
- The 1256×756 held-banner case is correctly reported as unverified: available frames show recovery, not a visible banner.
- Restoration matches baseline: HDMI-A-1 3840×2160 at 30 Hz, scale 1; workspace 1 and cursor `(1561, 782)`.

The report should retain the 1000×700 coordinate caveat and should not claim visible-banner input from the recovered frames. Remaining cases include visible held-banner input at 1256×756, keyboard-focus preservation, release outside the application window, physical input, and canvas-started subthreshold release over an actionable camera control.
