# Route-coordinate draft protection — native Wayland UX check

## Environment and constraints

- Hyprland, native Wayland; ElectroCAD workbench prototype on workspace 4.
- Checked the current prototype binary at 1000x700 and 1256x756. Chrome on workspace 2 and Ghostty on workspace 1 were untouched.
- Used the saved routed fixture `/tmp/electrocad-route-point-jump-root-3na9gian/electrocad.json`.
- No coordinate was applied or saved, and no simulation was run. All coordinate edits remained temporary drafts.

## Verified behavior

- P70 loaded with the selected saved context `x=69 m, y=0 m, z=0 m`; the three editors showed `69`, `0`, `0`. The header and Project panel both showed the design as saved.
- Changing P70 X to `68` left the selected saved context at `69 m`. The orange draft status said the values were not saved or simulated and that project geometry/results were unchanged until Apply. The project stayed marked saved.
- Go to the already-selected P70 preserved the changed X draft and its status.
- Previous from the changed P70 showed a confirmation naming P69. Keep editing closed the navigation prompt and preserved P70 X=`68` and the draft status.
- From P1, changing X to `0.1` and pressing Next showed a confirmation for P2. Discard and continue loaded saved P2 coordinates `(1, 1, 0)` and dismissed the prompt.
- Open with a draft-only change showed a replacement warning naming the unapplied route-coordinate draft. Keep preserved the draft and kept the project saved. Replace successfully reopened the fixture and reset the selected route point to the saved first point; the draft warning disappeared.
- Opening while a route-navigation confirmation was pending displayed the Open replacement prompt in the Project panel and the route prompt in Properties at the same time. They remained separate and understandable. Keeping the current project closed the Open prompt; the route-navigation confirmation remained pending and could later be discarded to load P2.

## UX findings

1. **Conditional navigation actions can be clipped at 1000x700.** With the Properties inspector scrolled near the draft status, `Discard and continue` was visible but `Keep editing` was cut off at the right edge. The action row was near the bottom of the inspector. At 1256x756 both actions fit when manually scrolled to them.
2. **Focus and scroll reveal need improvement.** The editor can be focused and changed while its conditional action/status section or selected-point context is outside the Properties viewport. Triggering navigation did not reliably reveal the entire decision area at 1000x700. At 1256x756, manual scrolling was needed to show the complete status and actions. The saved point context, full draft status, decision actions, and active coordinate editor could not all be kept visible together in the inspected scroll positions.
3. **Two simultaneous prompts fit, but require attention to both side panels.** The left Project replacement prompt and right route-navigation prompt were visually distinct. At compact size the route prompt's Keep action was clipped, so resolving the two decisions required careful panel-by-panel attention.

## Not tested

- Zero, malformed, and out-of-range Go while a coordinate draft exists.
- Role selection from the hierarchy/library while a draft exists.
- Whether keyboard-driven focus itself scrolls the decision controls into view; the confirmation paths were invoked by pointer in this check.
- Viewport picking during a changed draft. The source regression test covers deferred picks against the latest draft state.
- Screen-reader announcements.

## Evidence

- [P70 saved coordinates at 1000x700](p70-saved-1000x700.png)
- [Draft status at 1000x700](draft-status-1000x700.png)
- [Same-point Go preserves the draft](same-point-go-keeps-draft.png)
- [Previous confirmation at 1000x700](previous-confirmation-1000x700.png)
- [Keep editing preserves the draft](keep-editing-preserves-draft.png)
- [Draft-only Open confirmation](open-draft-confirmation-1000x700.png)
- [Keep in Open preserves the draft](open-keep-preserves-draft.png)
- [Successful Open clears the draft](open-replace-resets-draft.png)
- [Both prompts visible at 1000x700](both-prompts-1000x700.png)
- [Discard loads P2 at 1256x756](discard-navigation-loads-p2.png)
- [Navigation prompt at 1256x756](navigation-prompt-1256x756.png)
- [Wide inspector with the draft editor](wide-current.png)

## Final state

The fixture remained saved. The application was restored to workspace 4 at 1000x700 with the routed fixture reopened and no draft or confirmation prompt.
