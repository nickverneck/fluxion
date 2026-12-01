# Route-point jump UX review — native Wayland

## Environment and result

- Reviewed the current workbench prototype on Hyprland with its native Wayland window at 1000×700.
- Opened a disposable V2 project containing a 70-point outbound route. The route measured approximately 116.483 m.
- The direct point-number field reached Point 70 of 70 and displayed the saved endpoint coordinates `X=69 m, Y=0 m, Z=0 m`. After a successful jump from the point-number field, focus moved to X.
- Entering `71` showed `Enter a point from 1 to 70`; entering `0` showed `Point numbers start at 1`. In both cases Point 70 remained selected and its existing coordinates remained in the editor.
- With Point 70 selected, changed the unsaved X draft from `69` to `68`, left Y/Z unchanged, then focused Go and activated it with Enter. The same-point jump retained X=`68` and did not show a geometry error.

**Result:** no blocking UX issue found for P2 #17. The valid, invalid, keyboard-focus, and same-point draft-preservation paths worked in the live Wayland UI.

## Evidence

- [Point 70 and saved coordinates](ux-evidence/route-point-jump-wayland-2026-12-01/point-70-coordinates.png)
- [Out-of-range 71 preserves Point 70](ux-evidence/route-point-jump-wayland-2026-12-01/invalid-71-preserves-selection.png)
- [Zero index preserves Point 70](ux-evidence/route-point-jump-wayland-2026-12-01/invalid-0-preserves-selection.png)
- [Same-point Go preserves an unapplied X draft](ux-evidence/route-point-jump-wayland-2026-12-01/same-index-preserves-draft.png)

## Follow-up UX tasks

1. **Show the selected point in long-route previews.** The route list caps its rows at 64, so Point 70 is not represented by a row after navigation. Keep the cap, but show a small context window around the selected point (or an explicit selected-point row) with adjacent segment labels and lengths. Validate points 64, 65, and the final point.
2. **Mark the selected vertex in the 3D viewport.** A successful Go currently changes the inspector state while the viewport remains an unmarked centerline overview. Highlight the selected vertex and expose its one-based index; if it is outside the camera view, pan or provide a focus action. Confirm this view-only update does not dirty the project or modify geometry.

These follow-ups do not block direct point selection or its validation behavior.
