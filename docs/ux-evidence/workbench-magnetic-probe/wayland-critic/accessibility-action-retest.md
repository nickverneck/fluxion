# Magnetic probe native AT-SPI action retest

**Date:** 2026-12-05 (America/New_York)  
**Environment:** Hyprland 0.57.2, native Wayland (`xwayland=false`), HDMI-A-1 at 3840×2160 and scale 1.  
**Result:** P2 #35 passes. Native AT-SPI `Action.Click` on offscreen probe coordinates and direction radios now focuses the requested control and scrolls it into view at both 1000×700 and 1256×756. J stays selected throughout, including the original 1000×700 overlap that previously switched to Wh.

## Setup and retained result

I launched the current Workbench build, opened `/tmp/electrocad-magnetic-probe-review/electrocad.json`, and ran the model once to 5 s. The retained Results navigator reports **Sample 5 of 5 · t = 5 s**. Resizing and the accessibility actions below did not run another simulation or replace that result. The displayed endpoint remains 1.992 A, 47.841 V, 99.99% SOC, both wires at 25.01 °C, and a cumulative residual of about −1.014987e−14 J. J was selected before each action sequence.

The initial project file picker opened from the Open button was dismissed; entering the same fixture path in the Path field and pressing Return loaded the fixture. The captured [input log](accessibility-action-retest/input-log.jsonl) records setup and every native action.

## Probe X action at 1000×700

At Results bottom, X reported `showing=true`, `focusable=true`, and `enabled=true`, with stale bounds `[236,-635,151,29]`. J was selected before the call. Invoking AT-SPI `Action.Click` returned success; afterward X was focused at `[236,201,151,29]`, Results had scrolled to the middle, J remained selected, and Wh remained unselected. See the [before snapshot](accessibility-action-retest/x-action-before-1000.json), [after snapshot](accessibility-action-retest/x-action-after-1000.json), and paired screenshots ([before](accessibility-action-retest/x-action-before-1000.png), [after](accessibility-action-retest/x-action-after-1000.png)).

I also recreated the exact earlier failure geometry: X was clipped at `[236,164,151,29]`, overlapping the pinned Wh radio at `[293,164,37,29]`, with J selected and focused. After `Action.Click` on X, X was focused and revealed at y=201; **J stayed selected and Wh stayed unselected**. This confirms the former wrong-control activation is fixed. See the [overlap before snapshot](accessibility-action-retest/overlap-action-before-1000.json), [overlap after snapshot](accessibility-action-retest/overlap-action-after-1000.json), and screenshots ([before](accessibility-action-retest/overlap-action-before-1000.png), [after](accessibility-action-retest/overlap-action-after-1000.png)).

## Probe X action at 1256×756

At Results bottom, X reported `showing=true`, `focusable=true`, and `enabled=true` at stale bounds `[304,-469,188,29]`. After `Action.Click`, X was focused and revealed at `[304,201,188,29]`. J remained selected and Wh remained unselected. See the [before snapshot](accessibility-action-retest/x-action-before-1256.json), [after snapshot](accessibility-action-retest/x-action-after-1256.json), and paired screenshots ([before](accessibility-action-retest/x-action-before-1256.png), [after](accessibility-action-retest/x-action-after-1256.png)).

## Offscreen Against radio actions

At 1000×700, the Outbound Against radio began offscreen at y=−598. Its AT-SPI action selected and focused it, then revealed it at y=201; the Along radio was unselected and J stayed selected. At 1256×756, the Return Against radio began offscreen at y=−432. Its action selected and focused it, then revealed it at y=201; the Along radio was unselected and J stayed selected. The direction descriptions remained distinct and matched their selections. Evidence: [1000×700 before](accessibility-action-retest/against-action-before-1000.json), [after](accessibility-action-retest/against-action-after-1000.json), [before screenshot](accessibility-action-retest/against-action-before-1000.png), [after screenshot](accessibility-action-retest/against-action-after-1000.png); [1256×756 before](accessibility-action-retest/return-against-before-1256.json), [after](accessibility-action-retest/return-against-after-1256.json), [before screenshot](accessibility-action-retest/return-against-before-1256.png), and [after screenshot](accessibility-action-retest/return-against-after-1256.png).

The coordinate and radio entries still expose their pre-scroll `showing=true` state and stale offscreen extents before activation. The retested fix is the explicit AccessKit action routing: it focuses the requested control and reveals its saved prepaint bounds in the Results scroll area instead of activating the widget that happens to overlap those coordinates. The separate [source review](../source-review-offscreen-action-fix.md) covers the handler implementation and TestPlatform regression; this report verifies actual native AT-SPI dispatch.

## Cleanup and reproducibility

I closed only the review Workbench. The existing Ghostty client returned to its original `(22,22)` position and `3796×2116` size on workspace 1; monitor geometry and workspace topology matched the before snapshot. The cursor was restored to `(600,265)`. Toolkit accessibility, screen-reader preference, and AT-SPI `IsEnabled` were all false before and after; the exact values are recorded in the evidence directory. No physical keyboard, physical pointer, or screen-reader speech was tested; app input for setup used Hyprland-injected keys, and the target activations used the native AT-SPI Action interface.

The [environment record](accessibility-action-retest/environment.txt) identifies the exact binary, source, and lockfile hashes. The [SHA-256 manifest](accessibility-action-retest/SHA256SUMS) covers this report and the complete evidence directory.
