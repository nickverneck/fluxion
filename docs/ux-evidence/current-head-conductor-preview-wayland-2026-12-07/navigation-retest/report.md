# Field preview navigation retest

## Environment and method

- Retested the current Workbench on Hyprland 0.57.2 at native Wayland scale 1, 3840×2160. The application client reported `xwayland=false` at both tested window sizes, 1000×700 and 1256×756.
- Launched `./prototypes/workbench-ui/run.sh` on workspace 2. Ran the built-in read-only one-hour demonstration once; it completed at 3600 s with 3600 retained reports. No project was saved.
- Temporarily enabled `org.gnome.desktop.interface/toolkit-accessibility` and `org.a11y.Status.IsEnabled` for AT-SPI inspection. The screen-reader preference stayed false. The AT-SPI bridge was available through `/usr/bin/python3` and GI `Atspi`.
- Used AT-SPI actions, Hyprland-generated pointer events, and a temporary evdev virtual keyboard for Tab, Enter, and Space. `hyprctl` shortcut injection focused Field with Tab, but its Enter spelling did not activate the action; evdev `KEY_ENTER` and `KEY_SPACE` events did. This is an input-injection limitation, not a failed product activation.
- Closed only the Workbench process started for this retest, without saving. Restored toolkit accessibility and AT-SPI to false, kept screen-reader false, returned to workspace 2 and cursor `(353,295)`, and verified only the original Chrome and Ghostty clients remained. Before/after environment snapshots and the unchanged Hyprland configuration hash are included.

## P2 #54 — passed

The pinned **Field** action appears in the Results header beside Ledger and Tolerance. From the selected **Show Results view** tab, one sequential Tab focuses Field at both sizes. AT-SPI exposes it as a focused `Button` named **Show local conductor field preview**, with a `click` action and a description that says it changes only Results scroll position.

At both sizes, Enter, Space, and pointer click from the Results top reveal the local preview. AT-SPI Click from the Results top was exercised at 1000×700; the 1256×756 AT-SPI snapshot independently confirms the action and selected state there. The visible card contains its heading, both conductor choices, selected report/material summary, all six labeled SI readings, and the full caveat. Native AT-SPI bounds at 1000×700 were: heading `[185,202,584,19]`, conductor choices at y=225–254, six metric tiles at y=281–370, and caveat `[185,374,584,76]`. At 1256×756 the corresponding x positions widen; the caveat is `[253,374,694,76]`. The caveat ends at y=450, within the visible Results area at both sizes. Screenshots show the caveat fully legible; detailed material provenance remains below it in the scroll flow and in the accessible tree.

AT-SPI reports the preview choices as `RadioButton`s with `click` actions. Outbound is selected and Return is unselected on entry; activating Return changes the selected state, and activating Outbound restores it. The preview values are exposed with units. The observed sample was report 3600/3600 at 3600 s.

The state comparison covers all eight cumulative ledger list items with their exact values, project title, four-item component hierarchy, simulation status strings, and final summary. All remained identical through Field activation, preview-role selection, and Previous→Next sample navigation. The temporary sample change to report 3599 was restored to report 3600. No design property, simulation configuration, or viewport camera was edited, and no project was saved.

## Follow-up findings

1. **P2 #55 — reduce the keyboard distance from Field to conductor selection.** Focus stays on the pinned Field action after activation. A fresh sequential traversal required 25 Tab presses from that action to reach the selected Outbound radio. The intervening stops include sample navigation, charts and detail controls, sample details, energy units, battery properties, magnetic probe controls, and terminal locations. The radios work once reached, but selecting Return takes a long keyboard path.
2. **P3 #56 — keep the Results position indicator in sync after AT-SPI activation.** Immediately after AT-SPI Click revealed the preview at the Results top, the preview was visible but the pinned position chip still said `top` and the Up button was unavailable. Pointer and keyboard activation snapshots reported `middle` at the same visible preview position. Investigate the AT-SPI callback/prepaint refresh so the chip and enabled state match the applied scroll without another input event.

## Limits

This was a scale-1 Hyprland Wayland review using injected pointer and virtual-keyboard events, not physical keyboard, pointer, or wheel/trackpad input. Orca was not run, spoken output was not evaluated, and X11, fractional scaling, and a save/reopen cycle were not tested.

## Evidence

- [Results top at 1000×700](results-top-1000.png)
- [Sequential Tab focus on Field](field-focused-before-activation.png)
- [Enter activation at 1000×700](field-uinput-enter-1000.png)
- [Space activation at 1000×700](field-space-1000.png)
- [Pointer activation at 1000×700](field-pointer-1000.png)
- [AT-SPI activation at 1000×700](field-atspi-1000.png)
- [Enter activation at 1256×756](field-enter-1256.png)
- [Space activation at 1256×756](field-space-1256.png)
- [Pointer activation at 1256×756](field-pointer-1256.png)
- [AT-SPI snapshots and actions](input-log.jsonl)
- [25-Tab radio focus scan](radio-tab-scan.json)
- [Ledger and project-state comparison](state-comparison.json)
- [Before/after desktop and accessibility state](before.json), [after.json](after.json)
