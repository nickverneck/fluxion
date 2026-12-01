# Native Wayland review: saved route overlap hint

## Setup

- Hyprland 0.57.2 on native Wayland, 3840×2160 output at scale 1.
- Workbench client sizes: 1000×700 and 1256×756.
- Opened the disposable dense crossing fixture at `/tmp/electrocad-dense-crossing-route/electrocad.json`.
- Selected **Outbound wire** through the Design hierarchy, yielding saved context **Outbound · P1/101**.
- Did not run a simulation, save the project, or edit geometry. Closed the disposable app after capture; the fixture was left untouched.

## Findings

The cue explains exact-overlap behavior clearly: “At exact overlaps, clicks keep this route; switch roles in the Design hierarchy.” The saved route card also shows the selected role and point (`Saved · Outbound · P1/101`, `x -50 m · y 0 m · z 0 m`). Together, these make the tie behavior and the selected route context understandable.

At 1000×700 the cue wraps to three lines. At 1256×756 it wraps to two. It remains legible and inside the saved route card at both sizes. After one **Properties Down** action at either size, the rest of the Properties content moves, while the saved route summary and cue remain visible at the top. The saved role summary itself does **not** scroll away in these checks, including at 1000×700.

The Design hierarchy showed Outbound wire selected during both captures. This confirms the displayed saved-role context agrees with the selected hierarchy role. No P51 click was made: the requested before/after scroll states were captured and interaction stopped there.

The review used a virtual absolute pointer for the Properties scroll control; a physical mouse was not used. Screen-reader speech was not available for this review, so accessibility speech output remains unverified.

## Evidence

Each screenshot is cropped to the workbench client bounds.

| Client size | Before one Properties Down action | After one Properties Down action |
|---|---|---|
| 1000×700 | ![1000×700 before Properties Down](screenshots/1000x700-before-properties-down.png) | ![1000×700 after Properties Down](screenshots/1000x700-after-properties-down.png) |
| 1256×756 | ![1256×756 before Properties Down](screenshots/1256x756-before-properties-down.png) | ![1256×756 after Properties Down](screenshots/1256x756-after-properties-down.png) |

## Result

**Pass** for cue wrapping, clipping, readability, selected-route context, hierarchy-role consistency, and summary/cue persistence after one Properties scroll action at both tested sizes. Exact-overlap tie behavior is stated directly in the cue. P51 direct-click invariance and screen-reader speech were not evaluated in this pass.
