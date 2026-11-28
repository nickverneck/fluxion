# Workbench UX review — round 4

Date: 2026-11-28. Hands-on review of a fresh workbench instance on Linux/X11
with i3 at 3840×2160. This pass focused on the revised view-orientation widget.

## Checks performed

- At the 1000×700 client minimum (1004×704 i3 outer rectangle), the widget
  stayed inside the viewport and clear of Fit scene, Reset view, and the orbit
  hint. At 1256×756 client (1260×760 outer), the widget also stayed inside the
  viewport without colliding with those controls or the panel edges.
- Clicked all six signed view buttons. Each displayed the matching canonical
  camera-side view. The fixed snap grid stayed in the same position while
  changing views.
- Left-drag orbit, right-drag pan, and viewport wheel zoom changed the scene
  as expected. The three projected colored markers followed camera orientation
  while the six buttons stayed fixed.
- Keyboard focus was visible on the snap buttons. From the Battery hierarchy
  row, Tab navigation reached +X; Enter activated it. The next Tab reached −X;
  Space activated it. Shift+Tab from −X returned focus to +X.
- This review covered presentation and interaction only; it did not validate
  simulation physics or result accuracy.

Temporary screenshots were captured under the ignored
`target/workbench-ui/critic-*.png` path and are not checked into the repository.

## Findings and follow-up tasks

### P1 — Draw an actual projected axis triad

The widget’s rotating indicator currently consists of three colored dots and a
color legend. It has no common origin, connecting axis stems, or arrowheads.
The legend identifies each dot’s color, but a viewer cannot readily tell which
way each axis points in the viewport. This is most apparent in canonical views,
where one marker sits at the center and the other markers are isolated points.
The indicator therefore does not yet communicate orientation at a glance,
even though the snap buttons work correctly.

**Acceptance criteria:** Draw the positive axes from a visible common origin
using colored stems and direction cues (arrowheads or equivalent). Keep the
indicator camera-oriented and fixed-pixel, and keep the six snap targets fixed.
Confirm that +X, +Y, +Z, and an oblique view are immediately distinguishable at
1000×700 and 1256×756, with no clipping or overlap.

### P2 — Separate the indicator and snap-control labels

The widget is titled “VIEW ORIENTATION,” but its subheading “Projected triad”
is placed in a 58 px text box and visually truncates to “TRIAD.” The six-button
grid below has no visible “snap view” label. That makes the two widget sections
harder to distinguish: one reports camera orientation and the other changes
the camera.

**Acceptance criteria:** Use fully visible headings such as “Camera axes” and
“Snap view,” or equivalent wording, with enough width for the full labels at
the 1000×700 client size. Verify the headings remain distinct from the axis
legend and controls.

### P2 — Increase snap-button target height

The signed view buttons are 38×19 px. Pointer clicks and keyboard activation
worked in this pass, and no missed clicks were observed, but the narrow vertical
target is small for repeated precision use.

**Acceptance criteria:** Provide at least a 24 px high hit area per snap target
without moving targets when the camera orbits. Keep all six controls inside the
widget at the supported 1000×700 client minimum and retain visible keyboard
focus.

## Limits

This was an X11 review only. Wayland, screen-reader announcements, high-DPI
transitions, viewport picking, and GPU-error fault injection were not tested.
The scene remains an illustrative demo, not physical project geometry.
