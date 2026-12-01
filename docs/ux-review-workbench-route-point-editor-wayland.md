# V2 route-point editor Wayland review

## Scope and setup

The workbench was built from the current source and opened on native Wayland
under Hyprland at a 1000×700 client size. The review used a copy of the V2
three-point routed project in an isolated temporary working directory; the
repository fixture and original project were not changed. Testing was limited
to the route-point editor, its compact validation feedback, and the affected
simulation results.

## Results

- Tab and Enter advanced from Point 1 to Point 2 exactly once. Tab revealed the
  X field. Shift+Tab followed by Space advanced to Point 3 exactly once and
  left focus on the visible X field.
- Changing Point 3 to `(3, 3, 0) m` and applying updated the route total from
  approximately 5 m to approximately 5.16228 m, marked the project unsaved,
  and reset the displayed run state.
- A one-hour run completed at 3600 s with 3600 reports. Its energy residual was
  `−1.798e−9 J`.
- Applying duplicate Point 3 coordinates `(2, 0, 0) m` displayed the complete
  message `Edited route is invalid: 3D polyline segment 1 has zero length` at
  1000×700. Run #1, its result charts and KPIs, the valid project geometry, and
  the derived route length remained intact. The coordinates stayed in the
  editable draft and were not applied to the design.
- The invalid message wraps onto three short lines but remains fully visible
  beneath Apply. The coordinate fields retain their error color, and the
  completed result remains available in the same window.

The previous pass exposed a timing issue: GPUI's pinned next-frame callback
runs before drawing, so it read the old Apply bounds before the error row had
been laid out. The current implementation waits for the updated row to render,
then reads its recorded bounds and minimally scrolls the combined Apply/error
target into view. A source review confirmed the callback sequence and the
atomic validation path; automated tests cover compact reveal-offset geometry.

## Evidence

- [Next with Enter at Point 2](ux-evidence/workbench-route-point-editor-wayland/next-enter-p2.png)
- [Next with Space at Point 3](ux-evidence/workbench-route-point-editor-wayland/next-space-p3.png)
- [Valid Point 3 edit](ux-evidence/workbench-route-point-editor-wayland/valid-apply-p3.png)
- [One-hour run](ux-evidence/workbench-route-point-editor-wayland/one-hour-run.png)
- [Invalid duplicate-point feedback at 1000×700](ux-evidence/workbench-route-point-editor-wayland/invalid-point-error-1000x700.png)

## Follow-up

The preview lists only the first 64 points, so selecting a later point still
requires repeated Previous/Next activation. A one-based point-index jump or
keyboard-accessible point selection is tracked as P2 #17. Route creation and
deletion, conductor dimensions, pose/terminal editing, and route dragging are
outside this editor slice.
