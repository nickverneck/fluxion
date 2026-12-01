# Compact viewport controls implementation

The orientation/snap panel now starts collapsed. A 112×30 px `View controls`
button remains visible at the viewport corner; expanding it shows the existing
camera axes and six snap buttons, with a focusable `Hide` button in the panel
header. Both the collapsed toggle and expanded panel occlude scene picking.
Expanded/collapsed state belongs to the Workbench view and survives redraws; it
does not alter project data, camera pose, or simulation state.

At 3,360 px², the collapsed control occupies 11.4% of the previous 150×196 px
panel footprint. The expanded axes and snap layout remains unchanged. The tab
sequence is `View controls` → six snap buttons → `Run`; the toggle's accessible
name and expanded state change with the panel.

## Validation

- The prototype test suite passes 124/124, including the collapsed-footprint
  bounds test for 1000×700 and 1256×756 clients and the camera-control tab-order
  regression.
- Strict Clippy, rustfmt check, and `git diff --check` pass.
- Fresh native Wayland review confirmed mouse expansion/collapse and overlay
  occlusion, keyboard expansion/collapse and both-direction Tab traversal, and
  the collapsed/expanded layouts at 1000×700 and 1256×756. See the
  [independent Wayland review](ux-review-workbench-view-controls-wayland.md) and
  [screenshots](ux-evidence/workbench-view-controls-wayland/). The backlog item
  is complete for the tested paths; screen-reader behavior and error-banner
  occlusion remain under the broader renderer/accessibility review.
