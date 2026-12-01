# Route draft decision layout retest — native Wayland

## Environment and constraints

- Hyprland native Wayland, ElectroCAD workbench on workspace 4.
- Tested the rebuilt standalone prototype at 1000×700 and 1256×756.
- Used the saved 70-point routed fixture `electrocad.json` from the test working directory.
- Chrome on workspace 2 and Ghostty on workspace 1 were left untouched.
- No route edit was applied or saved, and no simulation was run. The final app was restored to the saved fixture at 1000×700 with no route draft or confirmation prompt.

## Results

At 1000×700, Outbound P70 loaded with saved coordinates `(69, 0, 0) m`. After changing only the X draft to `68`, Previous opened a P69 confirmation. The decision card scrolled into view and showed the full status and both full-width actions inside the Properties panel. Discard had a visible gold focus outline. Tab moved the outline to Keep editing; Shift+Tab returned it to Discard while the full card stayed visible.

Activating Keep editing with Enter closed the prompt and preserved P70, X=`68`, and the unapplied status. The X editor was revealed with its focus outline. A second Previous followed by Enter on Discard loaded saved P69 (`68, 2, 0 m`) and removed the draft status.

At 1256×756, a changed P69 X draft followed by Next showed the P70 confirmation with Discard and Keep side by side. Both complete labels and focus state fit in the Properties panel. The actions remain horizontal at this width.

## Evidence

- [P70 saved context at 1000×700](p70-saved-context-1000x700.png)
- [Draft status at 1000×700](draft-status-1000x700.png)
- [Compact confirmation with Discard focused](confirmation-discard-focused-1000x700.png)
- [Tab to Keep editing](confirmation-keep-focused-1000x700.png)
- [Shift+Tab back to Discard](confirmation-shift-tab-discard-1000x700.png)
- [Keep restores X focus and preserves the draft](keep-restores-x-focus-1000x700.png)
- [Discard loads P69](discard-loads-p69-1000x700.png)
- [Wide confirmation at 1256×756](confirmation-layout-1256x756.png)

## Limitations

- Tab and Shift+Tab were exercised at 1000×700. The wide-size pass verified horizontal layout, full labels, and visible focus, but did not repeat keyboard traversal.
- The selected-point context can still be above the visible region while the route editor and draft status are shown. This remains a separate inspector discoverability task.
- Screen-reader announcements were not tested.

## Final state

The app was relaunched, the saved fixture reopened, and the window restored to workspace 4 at 1000×700. The Project panel showed Saved, Outbound draft state was cleared, and no simulation was run.
