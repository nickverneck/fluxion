# Magnetic probe accessibility-fix retest

**Date:** 2026-12-05 (America/New_York)  
**Environment:** Hyprland 0.57.2, native Wayland (`xwayland=false`), 3840×2160 at scale 1.  
**Result:** P2 #34 passes at both tested sizes. P2 #35 remains open; the wrong-control activation reproduces at 1000×700.

## Accessible descriptions and selection

I launched the current Workbench under Hyprland, opened `/tmp/electrocad-magnetic-probe-review/electrocad.json`, and ran the fixture to 5 s. The Results magnetic probe was exposed at 1000×700 and 1256×756. At both sizes, all four radio names and descriptions agreed:

| Route choice | Accessible radio name | Accessible description |
|---|---|---|
| Outbound Along | `Outbound conventional current follows stored vertices` | `Maps positive discharge current along the saved vertex order of the Outbound route. Route terminal connectivity is not inferred.` |
| Outbound Against | `Outbound conventional current opposes stored vertex order` | `Maps positive discharge current opposite to the saved vertex order of the Outbound route. Route terminal connectivity is not inferred.` |
| Return Along | `Return conventional current follows stored vertices` | `Maps positive discharge current along the saved vertex order of the Return route. Route terminal connectivity is not inferred.` |
| Return Against | `Return conventional current opposes stored vertex order` | `Maps positive discharge current opposite to the saved vertex order of the Return route. Route terminal connectivity is not inferred.` |

Exact node names, descriptions, and selected/focused states are in the [1000×700 snapshot](accessibility-fix-retest/probe-visible-1000.json) and [1256×756 snapshot](accessibility-fix-retest/probe-visible-1256.json). These match the four source/TestPlatform assertions documented in the [independent source review](../source-review-accessibility-fix.md).

At 1000×700, compositor-injected pointer clicks selected Outbound Along and Return Against; the latter had focus. A Right key on the focused Return Against radio moved selection and focus to Return Along. See the [pointer state](accessibility-fix-retest/pointer-selection-1000.json), [keyboard state](accessibility-fix-retest/keyboard-selection-1000.json), and paired screenshots ([pointer](accessibility-fix-retest/pointer-selection-1000.png), [keyboard](accessibility-fix-retest/keyboard-selection-1000.png)). At 1256×756, the snapshot confirms both selected states and all four descriptions; Return Along had focus.

## P2 #35 offscreen action retest

At 1000×700, the clipped X-coordinate entry still reported `showing=true`, `focusable=true`, and `enabled=true` at `[236,163,151,29]`; its bounds overlap the pinned Wh selector at `[293,164,37,29]`. J was selected before invoking the X entry's AT-SPI `Action.Click`. The call returned success, but X remained unfocused; Wh became selected and focused, and J became unselected. See the [before snapshot](accessibility-fix-retest/offscreen-overlap-before-1000.json), [after snapshot](accessibility-fix-retest/offscreen-overlap-after-1000.json), and [after screenshot](accessibility-fix-retest/offscreen-overlap-after-1000.png). This reproduces the wrong-control activation.

At 1256×756, X was fully offscreen at `[304,-477,188,29]`, while still reported as showing, focusable, and enabled. `Action.Click` returned success but left X unfocused; J stayed selected and no unrelated control changed. See the [before snapshot](accessibility-fix-retest/offscreen-before-1256.json), [after snapshot](accessibility-fix-retest/offscreen-after-1256.json), and [after screenshot](accessibility-fix-retest/offscreen-after-1256.png). P2 #35 remains open for the stale offscreen accessibility bounds/action behavior and a regression test.

## Cleanup and reproducibility

The review app was closed without saving. The original Ghostty client remained at `(22,22)`, sized 3796×2116 on workspace 1; before/after client, monitor, and workspace snapshots match. The cursor was restored to `(600,265)`. Toolkit accessibility, screen-reader preference, and AT-SPI `IsEnabled` were all restored to `false`; the original and final values are recorded in the evidence directory. No screen-reader speech or physical input device was tested; pointer and keyboard events were compositor-generated.

The [environment record](accessibility-fix-retest/environment.txt) identifies the binary hash and repository revision. [SHA256SUMS](accessibility-fix-retest/SHA256SUMS) covers the evidence files and this report.
