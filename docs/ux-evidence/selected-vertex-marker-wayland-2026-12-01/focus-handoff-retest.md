# P2 #19 focus handoff retest — native Wayland

## Environment

- Hyprland, native Wayland, 1000 × 700 app window on isolated workspace 4.
- Opened the temporary 70-point route fixture; the project remained **SAVED PROJECT** throughout.
- Used keyboard input only for selection, point navigation, and focus activation. No design values were applied or saved.

## Results

- Selected Outbound and navigated to P70. The inspector showed the saved endpoint `(69, 0, 0) m`, route length approximately `116.483 m`, and the selected marker at the endpoint.
- Four Tabs from the X coordinate editor focused **Focus point**. Enter centered P70 in the viewport; the button's visible cyan focus ring remained after the camera update.
- One Shift+Tab focused **Apply point**.
- Seven additional Shift+Tabs reached Convection Apply after passing through Z, Y, X, Previous, Go, and Point number. At P70, Next is disabled and omitted from sequential focus. The next Tab from Convection Apply reached Point number (`70`) and showed a clear focus ring. This matches the source focus model, whose tests cover skipping disabled Next at the route endpoint. The ring on Point number was not separately captured immediately after exactly six reverse Tabs.
- The header stayed **SAVED PROJECT**, and the point coordinates and route context remained unchanged.
- The app stayed alive during this detached-process retest. The earlier run that ended during a 10-Tab batch used a process attached to a managed command session, so that exit did not establish a repeatable UI crash.

## Evidence

- [Focus point before activation](focus-point-before-activation.png)
- [Focus point ring after Enter](focus-point-after-enter.png)
- [Shift+Tab focused Apply point](focus-previous-to-apply.png)
- [Seven reverse Tabs; Point number area near clipped panel edge](focus-seven-reverse-tabs.png)
- [Point number ring visible after one additional Tab](focus-point-number-ring.png)
