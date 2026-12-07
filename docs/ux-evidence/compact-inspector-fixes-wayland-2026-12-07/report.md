# Combined compact inspector and project-name review

## Scope and runtime

Reviewed the merged product source at commit `5f7ae1b24cdc359c7a94dea0ca7ec5b9a8c760d1` using the clean release binary whose digest is recorded in [binary.sha256](binary.sha256). The build command, Rust version, source commit, and runtime environment are recorded beside this report.

The app ran on native Hyprland Wayland (`XDG_SESSION_TYPE=wayland`, `WAYLAND_DISPLAY=wayland-1`, `DISPLAY` unset). Hyprland client metadata reports `xwayland=false`. The walkthrough used exact client sizes 1000×700 and 1256×756 on workspace 1. Keyboard, pointer, and wheel input was compositor-injected; no physical device was used.

The walkthrough was read-only with respect to project and simulation data. I did not edit a field, press Apply, save/open a project, run a simulation, or interact with the viewport camera. The project stayed `NEW PROJECT`, the run identifier stayed blank, and the simulation remained `Ready`.

## P2 #48: Properties scroll after selection changes

At 1000×700, I keyboard-selected Load, scrolled Properties to its lower end with ten high-resolution wheel notches, and separately scrolled the hierarchy back to Battery. The capture [compact-load-properties-bottom.png](compact-load-properties-bottom.png) shows the Load inspector near its bottom. [compact-load-hierarchy-top.png](compact-load-hierarchy-top.png) shows Battery available while Properties remains scrolled. After a pointer click on Battery, [compact-load-to-battery-pointer.png](compact-load-to-battery-pointer.png) shows the Battery heading and opening explanation at the top of Properties.

I then changed among Battery, Outbound, Return, and Load by pointer and keyboard at compact and wide sizes. Each captured inspector shows the newly selected role’s heading and its opening explanatory text at the top. Compact screenshots include [Battery](compact-battery-pointer.png), [Outbound](compact-outbound-pointer.png), [Return](compact-return-pointer.png), [Load](compact-load-pointer.png), and the keyboard sequence [Outbound](compact-outbound-keyboard.png), [Return](compact-return-keyboard.png), [Load](compact-load-keyboard.png). Wide pointer and keyboard results are represented by [Battery pointer](wide-battery-pointer.png), [Outbound pointer](wide-outbound-pointer.png), [Return pointer](wide-return-pointer.png), [Load pointer](wide-load-pointer.png), and the keyboard transitions [Return](wide-return-keyboard.png), [Outbound](wide-outbound-keyboard.png), [Battery](wide-battery-keyboard.png), starting from the visible Load selection.

The single-way selection changed the scene highlight with the selected role; the camera view remained at its initial orientation. I did not use any viewport gestures or camera controls. Project name, design inputs, project dirty status, simulation status, and results remained unchanged in the captured UI.

## P2 #49: Full project name at compact width

At 1000×700 the field continues to show a shortened value, while hovering over it for one second displays the complete current name, `48 V discharge bench`, in a read-only tooltip. See [compact-project-name-hover.png](compact-project-name-hover.png). At 1256×756 the complete name is already visible; the same hover delay shows no extra tooltip. See [wide-project-name-hover.png](wide-project-name-hover.png).

Hovering did not change the project name, revision, inputs, dirty state, or run status. No edit, copy, or save action was performed.

## Restoration and limits

The app and virtual wheel device were closed. Afterward, workspace 1 was Ghostty-only and Ghostty was active. Before/after snapshots match for clients, workspace, active window, monitors, cursor, and Hyprland configuration-error state. The cursor is back at `(493, 491)`. Hyprland configuration hashes match, and `devices-after-close.json` has no remaining `ElectroCAD UX Critic Virtual Wheel` device. The restoration snapshots and hashes are included in this folder.

The accessibility tree and spoken screen-reader output were not exercised, so this review makes no spoken-feedback claim. TestPlatform could not provide an accessibility-tree dump in its implementation run; source review found that the existing name field retains its full accessible value.

The input log preserves two early wide-size coordinate probes that landed on adjacent, visible hierarchy rows while the hierarchy was scrolled. They only changed selection and were not used as the accepted pointer evidence; corrected row-center captures are named above. A first tiled-window resize also reached 1000×2116; the app was then floated and positioned for exact-size captures. These setup attempts did not change project data or compositor configuration.

No new distinct UX issue was found. The partially clipped lower hierarchy row at some initial scroll positions is consistent with the earlier workbench walkthrough and is already documented there; it is not filed again here.
