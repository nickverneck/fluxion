# Selected route marker — initial native Wayland UX review

Environment: Hyprland, 1000×700 ElectroCAD window on workspace 4, disposable route fixture, Outbound selected, saved project.

## P70 Focus point check

- Before activation, the route endpoint marker was visible with point 70 selected and coordinates `(69, 0, 0) m`.
- Four Tab presses from the X coordinate field moved the visible keyboard focus ring to **Focus point**.
- Enter activated it. The selected marker moved to the center of the viewport while the route shifted around it. The inspector retained point 70 and `(69, 0, 0) m`; the header remained **SAVED PROJECT**.
- Evidence: `critic-p70-before-focus.png`, `critic-p70-focus-ring.png`, `critic-p70-focused.png`.

## Original focus handoff finding

After activation, the Focus point ring was no longer visible. A reverse-Tab attempt did not reach the point-number field; navigation landed in the shared convection controls. Preserve or restore keyboard focus after camera-only actions, or provide a clearer focus handoff, so keyboard navigation remains predictable.

The point-number field was not checked in this initial run. No point coordinates or project data were edited.

## Resolution after the focus handoff update

The click handler now restores the tracked Focus point handle after the camera-only update. A fresh native Wayland retest confirmed that Enter centers P70 and leaves its cyan focus ring visible after the redraw; one Shift+Tab reaches Apply point. See [focus handoff retest](focus-handoff-retest.md).

At the last route point, the disabled Next button is removed from sequential focus. From Apply, seven reverse Tabs therefore pass through Z, Y, X, Previous, Go, Point number, and Convection Apply. The retest's next Tab returned to Point number with a clear ring. This matches the source tab-order model and its tests for skipping disabled Next. Broader focus and screen-reader coverage remains tracked under P1 #11.
