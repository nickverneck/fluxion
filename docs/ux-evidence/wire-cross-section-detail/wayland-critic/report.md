# Native Wayland UX critique: selected-wire cross-section detail

## Result

No blocking layout, scale-label, selection, or accessibility-tree issue was found. The card is a separate, fixed-size 2D read-only view. It keeps the selected conductor's AWG-derived nominal solid-round diameter and computes its shown magnification against the main viewport's current target-plane reference. The main 3D route remained labeled true scale with its centerline as the pick/measurement guide.

The card fits within Properties at both tested sizes once scrolled into view. At 1000×700, after selecting Outbound from the initial Properties position, two 64 px Properties-scroll actions exposed the complete card. At 1256×756, the card fit after a one-step upward adjustment from the prior compact scroll position. Neither adjustment changed route selection, viewport scale, model inputs, or results.

## Setup and actions

- Native Hyprland 0.57.2 Wayland client (`xwayland=false`) on HDMI-A-1 at 3840×2160, scale 1.
- Tested floating client bounds at (100,100), first 1000×700 and then 1256×756.
- Opened the copied evidence project `fixture-v3.json`, titled **70 point outbound context UX fixture**. It contains a 70-point outbound route and a one-segment return route. The source fixture in this directory has the same SHA256 as the prior route-envelope fixture.
- Selected Outbound, used **Inspect** at P1 to change the camera from full-route fit (5 m target-plane reference) to local route view (20 cm reference), and applied temporary AWG 14 and AWG 0 settings to compare detail refresh. Resized to 1256×756, then selected Return to check role and AWG refresh. No simulation was started and the fixture was never saved.
- Used the native AT-SPI tree and screenshots. AT-SPI was enabled only for this review. Orca was not running, so this does not assess spoken output.

## Scale and appearance observations

Values below come from the live card's AT-SPI description. The visible rows round the apparent diameter and factor for compact display. The magnification remains the ratio of a 32 logical-pixel diagram diameter to the nominal AWG diameter projected at the current target-plane scale.

| Window / view | Selected wire | Target-plane reference | Main apparent diameter | Detail diameter | Display factor |
|---|---|---:|---:|---:|---:|
| 1000×700, full route | AWG 12 | 5 m | 0.0373602 logical px | 2.052525 mm | 856.526× |
| 1000×700, local P1 | AWG 12 | 20 cm | 1.264126 logical px | 2.052525 mm | 25.314× |
| 1000×700, local P1 | AWG 14 | 20 cm | 1.002498 logical px | 1.627727 mm | 31.920× |
| 1000×700, local P1 | AWG 0 | 20 cm | 5.081980 logical px | 8.251463 mm | 6.297× |
| 1256×756, local P1 after resize | AWG 0 | 20 cm | 5.775583 logical px | 8.251463 mm | 5.543× |
| 1256×756, local P1, Return selected | AWG 12 | 20 cm | 1.436658 logical px | 2.052525 mm | 22.274× |

The factor changed when **Inspect** changed the target-plane scale, when the window width changed, when AWG changed, and when the selected wire changed. The visible 1256×756 Return card read approximately `Ø ≈2.05253 mm`, `1.44px → 32px`, `Mag ≈22.27×`, while the exact SI values remained in its accessible description. At full-route fit, AWG 14 remains a near-subpixel 3D route while its separate diagram stays visibly 32 logical pixels wide and is labeled with the computed factor. AWG 0 is visibly thicker in the true-scale route as well as in the detail; no hidden display-only multiplier was apparent.

- [AWG 12 full-route detail, 1000×700](cross-section-fully-visible-1000.png)
- [AWG 12 local P1 view, 1000×700](local-p1-1000.png)
- [AWG 14 local detail, 1000×700](awg14-cross-section-1000.png)
- [AWG 0 local detail, 1000×700](awg0-cross-section-1000-final.png)
- [AWG 0 resized local detail, 1256×756](wide-after-up.png)
- [Return selected at 1256×756](return-selected-1256.png)

## Accessibility and state

AT-SPI exposed a named `Outbound wire 2D conductor cross-section diagram` or `Return wire 2D conductor cross-section diagram` panel. The panel was `focusable=false`, had no actions or child focus stops, and included the exact SI diameter, current target-plane apparent diameter in logical pixels, computed factor, nominal solid-round assumption, insulation/stranding exclusions, and centerline picking/measurement explanation. The visible heading `2D · target-plane ref.` sits alongside the viewport's `REFERENCE SCALE · TARGET PLANE` overlay. The screenshots and tree do not establish screen-reader speech quality.

Changing AWG intentionally made the temporary fixture unsaved; selecting Return changed only the selected inspector context. No simulation was run, no results or energy ledger were created, and no save action occurred. I closed the workbench without saving, which discarded both temporary gauge edits.

## Environment restoration

The existing Ghostty client remained the only client after the review and returned to its original full tiled bounds at (22,22), 3796×2116 on workspace 1. The cursor returned to (600,265). Toolkit accessibility and the AT-SPI bus were restored to false; the screen-reader preference remained false and Orca remained stopped. See `environment-before.json` and `environment-after.json`.

## Limits and follow-up

This was a presentation and interaction review of one route fixture, one scale-1 monitor, and two window sizes. It did not assess color-vision accessibility, high-DPI behavior, Orca speech, physics accuracy, or GPU performance. No concrete defect was observed, so no new backlog item is recommended from this pass. The separate group remains a Properties detail and may require scrolling when the inspector starts at its top.

Raw AT-SPI snapshots, input events, window metadata, copied fixture, helper scripts, environment snapshots, and PNG captures are in this directory. `SHA256SUMS` covers the evidence files except itself.
