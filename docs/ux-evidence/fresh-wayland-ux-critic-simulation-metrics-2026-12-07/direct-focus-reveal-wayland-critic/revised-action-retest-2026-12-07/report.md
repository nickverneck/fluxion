# Revised native Wayland AT-SPI focus and reveal retest

**Date:** 2026-12-07 (America/New_York)
**Compositor:** Hyprland 0.57.2, native Wayland Workbench (`xwayland=false`)
**Source SHA-256:** `f58192ef70fe223b5a95dd55d744c29cd293c789673a43beeb2f46180140b085`
**Workbench binary SHA-256:** `b7a13fcf6aed19111af9675dcec1eca804ab833c31c34101d3b47f4e4062d89b`

## Result

The revised AccessKit `Action::Focus` handler passed the live direct-focus check. At 1000×700, focusing the offscreen Return wire initial-temperature entry moved its bounds from `[797, -432, 100, 37]` into the Properties panel at `[797, 132, 100, 39]`. It remained focused and showing. At 1256×756, focus held across resize with bounds `[977, 75, 172, 39]`; after moving focus away and scrolling the field offscreen again, direct focus moved it from `[977, -275, 172, 37]` to `[977, 132, 172, 39]`.

The exact post-focus screenshots show the teal focus border on the target entry at both sizes: [compact direct focus](direct-focus-revealed-1000x700.png), [wide direct focus](direct-focus-revealed-1256x756.png), and [focus held across resize](resize-held-focus-1256x756.png). Pixel inspection of a narrow strip around the target bounds found 496, 784, and 350 pixels respectively matching the configured accent RGB `#62D6D0` within ±8 per channel. The corresponding machine-readable bounds and pixel checks are [compact](direct-focus-revealed-1000x700-check.json) and [wide](direct-focus-revealed-1256x756-check.json).

The measured Properties panel rectangles were `[784, 55, 1000, 480]` at compact size and `[964, 55, 1256, 533]` at wide size, in window-local screenshot coordinates. The target bounds were fully inside those visible regions in all three post-focus captures.

## State preservation and driver correction

The selected hierarchy item remained `Return wire: Cu · AWG 12 · 2.00 m`, and the inspector remained `Properties for Return wire`. Its `selected=true` state stayed true; its `focused` state changed from true to false when focus correctly moved to the temperature input. That is focus transfer, not a selection change. The pre/post AT-SPI trees contained 53 normalized accessible identities at each size when compared by name, role, and selected state. Compact identities matched exactly. At wide size, two scroll-only labels changed as expected when the viewport moved; excluding `More properties …` and `Scroll Properties …` yielded identical pre/post identity hashes. Focus state, extents, and geometry are excluded because focusing and revealing intentionally change them. See [normalized comparison](normalized-comparison.json), [pre-focus trees](compact-properties-bottom-1000x700.json) and [wide pre-focus tree](wide-properties-bottom-1256x756.json), and [post-focus trees](direct-focus-revealed-1000x700.json) and [wide post-focus tree](direct-focus-revealed-1256x756.json).

The first run completed all three focus probes and restored the desktop, then its driver exited with status 1 because an overly broad equality check compared transient focus and bounds. This was a validation-script defect; it did not invalidate the captured native measurements. The selected item and heading were stable, and normalized pre/post tree comparisons pass. The exact exception is preserved in [driver stderr](driver.stderr.log) with the [exit summary](driver-exit.json). The driver comparison has since been corrected to compare stable identity only. Per the coordinator’s instruction, the UI was not rerun after this correction.

No project value was edited or saved, and no simulation was started. This is native UI evidence for the direct-focus behavior; it does not test Orca speech output. AT-SPI emitted adapter unknown-signature warnings while returning the tree and focus results.

## Desktop restoration

The test began on workspace 1 with Google Chrome focused, Ghostty and Chrome tiled as the only clients, cursor `(364, 146)`, AT-SPI disabled, toolkit accessibility disabled, and screen-reader enabled false. [Restoration checks](restoration-check.json) confirm exact restoration of active workspace/window, cursor, both existing client geometries, workspace set, monitor layout, and accessibility flags. An independent post-run check also found the Chrome window focused, cursor `(364, 146)`, both original clients at their original geometry, and `busctl` reporting AT-SPI disabled.

The [capture driver](critic.py), [before snapshot](desktop-before.json), [after snapshot](desktop-after.json), and [external accessibility check](external-accessibility-after.txt) are retained. [SHA256SUMS](SHA256SUMS) covers all files in this retest folder except itself.
