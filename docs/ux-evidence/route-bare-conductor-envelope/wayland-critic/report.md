# Native Wayland UX critique: routed bare-conductor envelope

## Recommendation

Keep the true-scale conductor envelope and its always-visible centerline guide. Add a separate, explicitly labeled magnification view or selected-wire detail inset for ordinary wire gauges. Do not enlarge conductors silently in the main physical view. At the tested 20 cm target-plane scale, AWG 14 remains effectively a one-pixel line beside its guide; on the 5 m full-scene fit it is visually indistinguishable from the guide. AWG 0 becomes plainly visible at the 20 cm local inspection scale. A magnified detail should state its scale factor and preserve the distinction between rendered conductor surface and selection/measurement centerline.

## Setup and actions

- Native Hyprland Wayland session, Hyprland 0.57.2; app client reported `xwayland=false`.
- Tested floating app sizes were exactly 1000×700 and 1256×756, positioned at (100,100), on a 3840×2160 monitor at scale 1.
- Opened the evidence fixture `fixture-v3.json`, a routed 70-point outbound conductor (69 segments, about 17.934 m) and return conductor. It is not the user's design.
- Selected the outbound wire; inspected full-scene fit and local P1 view, changed the draft conductor gauge between AWG 14 and AWG 0, and used Fit scene after resizing. Diameter values were checked in the native AT-SPI tree.
- At both sizes, the badge says “BARE-METAL ENVELOPES · TRUE SCALE” and “CENTERLINES ARE VIEW GUIDES · NO INSULATION/TERMINALS/POSES.” Its AT-SPI description explains that AWG-derived nominal radii are used, f32 rendering may not resolve thin radii, no exaggeration is applied, and centerlines are guides rather than surfaces.
- In the wide layout the badge's accessible bounds `[257,111,448,48]` and Fit scene button `[693,111,70,29]` overlap horizontally by 12 px. The text remained legible and the button still worked when clicked inside that shared rectangle. The reference scale remained separate. Recommend a small gutter/width adjustment to remove the bounds overlap.
- At 1000×700, route selection by clicking the outbound route after selecting Return changed the selected hierarchy/property panel to Outbound. After resizing to 1256×756, local point inspection and Fit scene both changed the camera as labeled. No route geometry was edited.
- Badge/status copy and accessible names/descriptions were inspected in the AT-SPI tree. AT-SPI exposure was verified; spoken output through a screen reader was not evaluated.

## Gauge and scale observations

| Window | View | Gauge | Nominal bare diameter | Observation |
|---|---|---:|---:|---|
| 1000×700 | Full scene, 5 m reference scale | AWG 14 | 1.6277266337915051e-3 m | Tube is visually indistinguishable from the centerline guide. |
| 1000×700 | Local P1, 20 cm reference scale | AWG 14 | 1.6277266337915051e-3 m | Still near a one-pixel line; badge and scale remain readable. |
| 1000×700 | Local P1, 20 cm reference scale | AWG 0 | 8.2514628021714640e-3 m | Polygonal envelope is visibly broader than the centerline. |
| 1256×756 | Full scene, 5 m reference scale | AWG 14 | 1.6277266337915051e-3 m | Still visually reads as a thin line. |
| 1256×756 | Local P1, 20 cm reference scale | AWG 14 | 1.6277266337915051e-3 m | Still near a one-pixel line. |
| 1256×756 | Local P1, 20 cm reference scale | AWG 0 | 8.2514628021714640e-3 m | Clearly visible faceted envelope. |

The nominal diameters agree with the application’s AWG-derived SI labels and accessible descriptions. The viewport's text accurately sets expectations about subpixel radii and no min-pixel exaggeration. The main product gap is discoverability/inspection for ordinary gauges, not misleading physical scale.

## State safety and restoration

No simulation was run, no save action was issued, and no result or energy-ledger values were produced. Gauge edits made only the temporary fixture instance show `UNSAVED CHANGES`; the app was closed without saving. The copied evidence fixture remained the loaded project. Environment snapshots show restoration to the original desktop: only the original Ghostty client remains; workspace 1 is active; the original cursor position (600,265), monitor mode/scale, toolkit accessibility=false, screen-reader-enabled=false, and AT-SPI IsEnabled=false are restored. See `environment-before.json` and `environment-after.json`.

## Evidence files

- `fit-awg14-1256-verified.png/json`: wide full-scene AWG 14, true-scale route.
- `local-p1-awg14-1256-verified.png/json`: wide local AWG 14, 20 cm scale.
- `local-p1-awg0-1256.png/json`: wide local AWG 0, 20 cm scale.
- `outbound-awg14-applied-1000.png/json` and `local-p1-awg14-1000.png/json`: compact full-scene and local AWG 14.
- `local-p1-awg0-1000.png/json`: compact local AWG 0.
- `route-click-through-awg0-local-1000.png/json`, plus `return-selected-local-awg0-1000.json`: before/after route-selection state.
- `wide-badge-fit-overlap-click.png/json`: Fit scene clicked within the badge/button bounds intersection.
- `input-log.jsonl`, `workbench.stdout.log`, `launch.json`, fixture and script hashes, and environment snapshots provide raw interaction/environment evidence. SHA256SUMS covers all files in this directory except itself.

## Limits

This is a visual interaction review of one routed fixture on one native Wayland session and one monitor. The 3D render is evaluated for presentation only; no physics, GPU performance, color-vision, high-DPI, or spoken screen-reader claim is made. No source, backlog, saved design, or simulation result was changed by this review.
