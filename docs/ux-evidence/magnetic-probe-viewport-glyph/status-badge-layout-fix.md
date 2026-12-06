# Magnetic probe status badge spacing implementation

**Date:** 2026-12-05  
**Status:** Source, TestPlatform layout regression, source review, and native Wayland retest pass. P2 #36 and P3 #10 are complete. See the [post-fix Wayland report and evidence](wayland-critic/status-layout-retest/report.md).

The status card now starts 90 logical pixels from the viewport top. The compact route disclaimer wraps to three lines, so this leaves at least 8 px between the badge and the status card at both requested sizes. The status remains a visual-only AccessKit `Status`; the accessible name and magnetic-field explanation are unchanged. The overlay does not change the viewport input path or any project, result, selection, or camera state.

## Measured TestPlatform bounds

Bounds below are `(x, y, width, height)` in logical pixels. The vertical gap is `status top − route badge bottom`; negative values mean overlap.

| Window | Measurement | Magnetic-probe status | Route badge | Gap |
|---|---|---:|---:|---:|
| 1000×700 | Before | `(193, 202.5, 360, 68.5)` | `(189, 148.5, 412, 68.5)` | `−14.5 px` |
| 1000×700 | After | `(193, 226.5, 360, 68.5)` | `(189, 148.5, 412, 68.5)` | `9.5 px` |
| 1256×756 | Before | `(261, 202.5, 360, 68.5)` | `(257, 148.5, 500, 49)` | `5 px` |
| 1256×756 | After | `(261, 226.5, 360, 68.5)` | `(257, 148.5, 500, 49)` | `29 px` |

The initial native Wayland review measured the pre-fix status card at `(193, 202, 360, 67)` and `(261, 202, 360, 67)` in its AT-SPI snapshots. It reported about 13 px of route-badge overlap at both sizes. The fresh post-fix retest measured status bounds `(193, 226, 360, 67)` and `(261, 226, 360, 67)`, confirmed the full heading/body and positive badge clearance at both sizes, and verified route picking through the status card. Native screenshots, accessibility data, and logs are in the [retest evidence directory](wayland-critic/status-layout-retest/); its SHA256SUMS manifest has been verified.

## Regression coverage

The TestPlatform ready-status regression runs at 1000×700 and 1256×756. It requires an 8 px minimum status-to-badge gap, checks that the status does not intersect the camera controls, checks the accessible status name and explanatory text when an accessibility tree is available, and retains the project/result/ledger/sample/selection/camera state invariant checks for ready and no-glyph states. TestPlatform does not render wgpu geometry or verify native route picking; those native checks passed in the post-fix Wayland retest linked above.
