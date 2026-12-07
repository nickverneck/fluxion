# Results scroll refresh — native Wayland retest — 2026-12-07

## Setup

Reviewed the post-frame refresh fix in the Workbench on Hyprland 0.57.2, native Wayland, HDMI-A-1 at 3840×2160, scale 1, 30 Hz. The app reported `xwayland=false`. The one-hour run retained 3600 reports and completed at 3600 s in about 2.1 s of wall time.

The starting desktop was workspace 1 with only Ghostty tiled at `(22,22)`, 3796×2116. AT-SPI was enabled only for this review. Both `toolkit-accessibility` and `org.a11y.Status.IsEnabled` were restored to false after cleanup. Start and cleanup compositor/settings state are in [`desktop-start.json`](desktop-start.json) and [`desktop-after-cleanup.json`](desktop-after-cleanup.json).

The test uses the current build and the AT-SPI task driver. At each size, it resets Results to the top, presses End once, waits for the redraw, and captures the position chip/Up state before invoking any other action. It then activates Ledger and Tolerance and captures the full accessibility tree and screenshot for each state.

## Results

At **1000×700** and **1256×756**, one End action placed the first energy entry in view and immediately updated the position chip to `middle`; the Up control was enabled. At 1000×700, the first cumulative entry was at client-relative y=304 (it was at y=1099 before End). At 1256×756 it was also at y=304. The screenshots and AccessKit/AT-SPI trees for the before-End, after-End, Ledger, and Tolerance states are saved alongside this report.

The Ledger action exposed the cumulative energy entries at both sizes. The Tolerance action exposed the full assessment, including both tolerance inputs, Apply & assess, and the current NO LIMIT status. The complete state summary and visibility extents are in [`semantic-state-check.json`](semantic-state-check.json).

Semantic comparisons exclude layout rectangles, which change when scrolling. They confirm the project name (`48 V discharge bench`), selected Battery role, selected sample 3600, completion status, all run-level ledger values, and residual remained unchanged after End, Ledger, and Tolerance at both sizes.

| Size | End position | Up enabled | First energy row visible | Tolerance controls visible |
|---|---|---:|---:|---:|
| 1000×700 | middle | yes | yes | yes |
| 1256×756 | middle | yes | yes | yes |

Evidence:

- [End, 1000×700](after-end-1000x700.png), [Ledger, 1000×700](ledger-jump-1000x700.png), [Tolerance, 1000×700](tolerance-jump-1000x700.png)
- [End, 1256×756](after-end-1256x756.png), [Ledger, 1256×756](ledger-jump-1256x756.png), [Tolerance, 1256×756](tolerance-jump-1256x756.png)
- Full accessibility trees: `before-end-*`, `after-end-*`, `ledger-jump-*`, and `tolerance-jump-*` JSON files in this directory

## Viewport and limits

No camera gestures were sent during the retest. After the scroll checks, the viewport was reopened at 1256×756 ([capture](viewport-after-scroll-1256x756.png)). Its rendered scene pixels in the 3D viewport region are bit-identical to the prior native Wayland post-scroll capture; the comparison is recorded in [`semantic-state-check.json`](semantic-state-check.json). The prototype has no live internal camera-state inspector, so this is a visual comparison rather than a direct camera-state assertion.

All input was compositor-generated or invoked through AccessKit. Physical keyboard/mouse input and audible screen-reader speech were not tested. This was a UI behavior check, not an independent physics validation.

## Test-driver notes

The first attach attempt found `toolkit-accessibility=true` but `org.a11y.Status.IsEnabled=false`, so AT-SPI did not expose the app. Enabling the bus status allowed the review to proceed; both values were restored afterward. An early test-harness comparison also included accessibility extents and therefore treated expected scroll movement as a data change. The final comparison omits extents and separately checks them for visibility. A final helper lookup used an older tab name; the actual current name `Show Viewport view` was used to capture the post-scroll viewport.

## Desktop cleanup

The Workbench was closed. Workspace 1 is active again with only Ghostty at `(22,22)`, 3796×2116, tiled. `toolkit-accessibility`, `org.a11y.Status.IsEnabled`, and screen-reader are all false. See [`desktop-after-cleanup.json`](desktop-after-cleanup.json).
