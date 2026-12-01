# Workbench UX critique — round 43

## Environment and scope

- Hyprland, native Wayland, ElectroCAD on isolated workspace 4.
- Inspected the saved 70-point routed project with P70 selected at 1000×700 and 1256×756. The app was returned to 1000×700 afterward.
- Chrome on workspace 2 and Ghostty on workspace 1 were untouched.
- No route values were typed, applied, or saved; no simulation was run.

## Observations

- The route-only badge clearly states that the view contains centerlines, is not to scale, has no component poses or terminal locations, and does not model diameter.
- At both sizes, the selected P70 marker is a small gold outlined diamond at the saved route endpoint. The `Focus point` control is visible in the viewport toolbar. At 1000×700, the marker remains distinguishable from the cyan and orange routes.
- The project continues to show `SAVED PROJECT` and the left panel says `Saved`.
- The Properties panel was scrolled partway through Geometry at both sizes. At 1000×700, the selected-point section was clipped above the viewport; only its final segment row appeared at the top. At 1256×756, the view began at Previous/Next and showed coordinate editors plus the first route preview rows, while the point-number control and selected-point context were above the visible area. I did not move the inspector scroll position during this review, so I cannot tell whether this was retained state or the default position after the earlier test.
- At both sizes the visible X-coordinate editor looked empty while Y and Z displayed `0`. The selected point context was scrolled out of view in these screenshots, so I could not independently compare the field with the saved P70 X value. The project remained saved. This may be an unapplied editor draft left by prior interactions; the cause is unconfirmed.
- There is no persistent scrollbar visible in the Properties panel in either screenshot. That makes the clipped point context and offscreen point-number control less discoverable when the panel is in this scroll position.

## Proposed follow-up tasks

1. **Make the route inspector’s scroll state discoverable and preserve selected-point context.** Reproduce with a long route at 1000×700 and 1256×756 after focusing a coordinate control. Keep the selected point number/context available when practical, or add a visible scroll affordance; verify the label, point-number control, context, and active editor can all be reached without guessing.
2. **Clarify unapplied route-coordinate drafts.** Open a fresh saved route fixture, jump to P70, and verify the X/Y/Z fields show the exact saved coordinates. If drafts intentionally diverge from saved geometry, visibly mark that state and restore the saved values when the user changes points. Add a regression test for jump-to-point followed by inspecting each coordinate field.
3. **Check selected-marker legibility at camera extremes.** The marker was visible at this framing, but its size is world-space with a clamp. Measure projected pixel size after extreme zoom, close focus, and viewport resize; adjust the clamp or rendering strategy if the marker becomes too large or too small.

## Evidence

- [P70 inspector at 1000×700](route-p70-inspector-current-1000x700.png)
- [P70 inspector at 1256×756](route-p70-inspector-1256x756.png)

