# Hierarchy scroll controls — native Wayland UX check

## Environment

- Hyprland on native Wayland (`xwayland=false`), ElectroCAD workbench on workspace 4.
- Checked 1000×700 and 1256×756 client sizes with the new project and Battery selected.
- Chrome on workspace 2 and Ghostty on workspace 1 were untouched.
- No design value was edited, saved, or simulated. A persistent evdev UInput pointer supplied pointer clicks; `wtype` supplied Tab input.

## Results

- The pinned `Hierarchy / 4 roles` header, `Scroll` cue, Up/Down buttons, Battery shortcut, and keyboard hint remain visible while the hierarchy rows move.
- At 1000×700, two Down clicks reached Return and Load; Down changed to its muted boundary appearance. Two Up clicks restored Battery and Outbound; Up was muted at the top. See [top](1000-top.png), [one step down](1000-down1.png), [bottom](1000-down2-bottom.png), and [restored top](1000-up2-top.png).
- At 1256×756, two Down clicks exposed Outbound, Return, Load, and the loop footer; Down became muted at the bottom. Two Up clicks restored Battery, Outbound, and Return; Up was muted at the top. Both controls fit beside the Battery shortcut with no clipping. See [top](1256-top.png), [one step down](1256-down1.png), [bottom](1256-down2-bottom.png), and [restored top](1256-up2-top.png).
- Properties continued to show Battery, and the central viewport did not move when the hierarchy scrolled. Pixel comparison of the viewport crop before/after scrolling reported zero changed pixels at both sizes.
- After clicking Battery and pressing Tab, focus moved to Outbound at both sizes while Properties continued to show Battery. The pointer-only Up/Down controls did not take a sequential Tab stop. See [1000×700](1000-tab-to-outbound.png) and [1256×756](1256-tab-to-outbound.png).
- A virtual-pointer wheel attempt over the tree caused no visible scroll or camera change (viewport crop difference was zero). The injection did not establish that a wheel event reached the application, so physical wheel/trackpad delivery remains unverified; this is not evidence that wheel scrolling is broken. See [virtual wheel attempt](1256-virtual-wheel-attempt.png).

## Outcome

The pointer controls reliably reach all four roles and keep the header, selection, and camera stable at both short sizes. Keyboard tree navigation continues to work independently. The physical wheel/trackpad path still needs a real-device check.
