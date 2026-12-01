# Route metric scale ruler — native Wayland UX review

> Historical pre-fix evidence. The follow-up review discovered that this
> session's app process was still mapped to the executable from before the
> layout/copy fix. These captures record the defect that motivated the fix;
> current rebuilt-binary validation is in [fix-wayland-critic.md](fix-wayland-critic.md).

## Scope and setup

Reviewed the current workbench prototype on native Hyprland Wayland at 1000×700 and 1256×756, display scale 1. The saved routed project fixture was opened without saving, editing geometry, or running a simulation. The central viewport rendered the saved outbound and return route centerlines.

## Findings

- The target-plane scale card remains inside the viewport at both sizes and is legible at the larger size, but its lower content is obscured by the always-visible camera instruction strip at the bottom-left. At both window sizes, the strip covers part of the `20 m` label and scale bar area. The card and instruction strip occupy the same corner. See [1000×700](wayland-1000x700.png) and [1256×756](wayland-1256x756.png).
- The card is positioned away from the collapsed camera controls and does not overlap the visible route trace in this fixture. At the two tested sizes, resize kept the card within the viewport; its label remained `20 m` and its bar stayed approximately the same logical width.
- Scale wording is ambiguous in the compact 1000×700 layout. The header says `Not to scale`, and the viewport badge says `ROUTE CENTERLINES · NOT TO SCALE`, while the new ruler presents a meter reference. The second badge line says component poses, terminals, and diameter are omitted, which narrows the intended caveat, but the two `NOT TO SCALE` phrases can still imply that the saved route geometry itself is not scaled. At 1256×756 the header changes to `Illustrative scene · direct wgpu`, but the route badge still says `NOT TO SCALE`.
- Recommended wording should scope the limitation to what is absent (component poses, terminal locations, and conductor diameter) and identify the centerline geometry as metric, with the ruler explicitly described as a reference at the camera target plane. For example: `METRIC ROUTE CENTERLINES · COMPONENT POSES AND DIAMETER OMITTED` plus the existing `REFERENCE SCALE · TARGET PLANE` heading.
- The runtime AT-SPI tree exposed the scale card as a panel with the full accessible name: `Reference scale: 20 m at the camera target plane. Perspective scale changes with depth.` The spoken announcement/pronunciation was not tested.

## Interaction limits

The scale label remained `20 m` after resizing between the two tested sizes. I attempted AT-SPI synthetic wheel input at the viewport and a synthetic click on a visible route segment; both calls returned success but produced no camera or selection change. Therefore this review does not establish zoom/orbit/pan refresh behavior or pointer pass-through around the card. A real pointer/device event was not available for this review. Focused source tests independently cover camera projection, target-plane scale math, zoom changes, aspect behavior, and logical-pixel sizing.

Native 2× display scaling was not available; the implementation's automated tests simulate equal logical bounds at 1× and 2× backing scales.

## Restored state

After review, the saved `Route UX review` project remained unchanged, Battery was selected, the window was restored to 1000×700, the camera was reset to its default view, Properties was at the top, results remained blank, and no dialog was open. AT-SPI `IsEnabled` was restored to `false`.
