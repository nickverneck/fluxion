# P70 coordinate draft audit — native Wayland

## Environment

- Hyprland, native Wayland, ElectroCAD window at 1000×700 on workspace 4.
- Temporary 70-point routed fixture, Outbound selected, P70 selected, header `SAVED PROJECT`.
- No route coordinate was typed or applied; no save or simulation run occurred. Workspace 2 Chrome and workspace 1 Ghostty were untouched.

## Results

- Before changing the selected point, the P70 selected-context card showed the saved route coordinate `(69, 0, 0) m`, while the X editor was blank and Y/Z showed `0`. The header and project panel both remained saved. See [P70 draft before reload](coordinate-draft-context-before-reload.png).
- I entered `69` only in the Point number field and pressed Enter to navigate to P69. Its selected-context card showed `(68, 2, 0) m`, with adjacent segment lengths. See [P69](coordinate-draft-p69.png).
- I focused Next and activated it once to return to P70. The context still showed `(69, 0, 0) m`, and the X/Y/Z editors then showed `69`, `0`, and `0`. The project remained saved. See [P70 after point-draft reload](coordinate-draft-p70-after-reload.png).

This confirms that the blank X value was an unapplied editor draft, not a change to the saved route geometry. Selecting another point and returning reloads the saved coordinates. The review did not establish how that empty draft was entered.

## UX follow-up

The coordinate editor does not visibly distinguish an unapplied draft from the saved route coordinate, and changing points discards the draft. Consider marking edited coordinates as drafts and providing a clear revert-to-saved action or confirmation before discarding a changed draft. Add a regression case for a blank/changed coordinate draft, selected-point context, point navigation, and the resulting saved coordinate display.

The initial view before inspector scrolling is included as [P70 inspector before context reveal](coordinate-draft-before-reload.png).
