# Independent evidence review

**Date:** 2026-12-04
**Result:** Passed for the claims in `report.md`.

A fresh reviewer checked the report against the screenshots, event log, client geometry, pixel-difference output, cleanup records, and SHA-256 manifest. All 39 original manifest entries verified. The captures and compositor logs support valid blank-viewport starts at app-local `(200,200)` for 1000×700 and the corrected `(270,200)` for 1256×756. Camera motion is visible while each pointer is held outside the client; Battery remains selected; and each held-outside/released image pair is pixel-identical.

The reviewer confirmed that the separate 3 px edge gestures began in blank Properties-pane margins, so they do not support a canvas-started subthreshold claim. The first 1256×756 attempt is explicitly discarded. Synthetic Hyprland input at scale 1 and the absence of internal event tracing are accurately stated limitations. Cleanup evidence confirms the monitor mode/scale, workspace, cursor, and original Ghostty client were restored.

The evidence supports marking **release outside the application window** verified for canvas-started drags at these two sizes. It does not close the held-banner input check, canvas-started subthreshold release over an actionable camera control, or physical mouse/trackpad validation.
