# P2 #24 refined-source Wayland retest

## Setup

Built the current prototype with `cargo build --manifest-path prototypes/workbench-ui/Cargo.toml --bin electrocad-workbench-prototype` (success). Relaunched PID 248140 on native Wayland (`xwayland=false`) in workspace 3. The active fixture was `selected-point-context-wayland-2026-12-01/70-point-outbound-route.json`, with 70 outbound route points. Workspace 2 was restored after the checks; workspaces 1–2 and Chrome were not modified.

## Results at 1000×700

- The 3 s run completed (`Sample 3 of 3 · t = 3 s`). Measuring saved P1→P2 displayed the chord as approximately 25.5147 cm. The `Inspect route` and `Edit route` actions shared one pinned row.
- Clicking `Edit route` focused the existing point-number field and brought its `Go` control into view. Focusing Measure, pressing Tab, then Return on Edit route produced the same result. P2 and then P1 could be selected with Go.
- After entering `.1` for P1 X and waiting 1 s, AT-SPI reported the X field at y=433–464 within Properties. Saved P1 remained `x 0 m · y 0 m · z 0 m`; the completed 3 s run remained visible.
- **Draft-status visibility failed.** The full message was exposed in the accessibility tree, with bounds y=129–272, but the screenshot shows it covered by the saved-point card and pinned controls. The message was not readable in Properties. See `25-draft-01-1000.png` and `.log`.

## Results at 1256×756

- The same completed 3 s run and P1→P2 measurement remained present; the measured segment card showed approximately 25.5147 cm in the Properties view. `Inspect route` and `Edit route` shared one row.
- Click and Tab→Return on Edit route each revealed the existing point-number field and Go. Navigating to P2 while `.1` was pending prompted for confirmation; discarding the draft changed no saved geometry. Go then returned to P1.
- After entering `.1` and waiting 1 s, the X field was fully visible at y=485–516. Saved P1 remained at x=0 m and the completed 3 s run remained unchanged.
- **Draft-status visibility failed.** The full message was present in AT-SPI at y=238–324, but the screenshot shows only its trailing text; the upper portion is overlapped by the route-measure controls. The complete message was not readable in Properties. See `25-draft-01-1256.png` and `.log`.

## Acceptance summary

The refined same-row layout, route-edit reveal, Go navigation, saved-geometry preservation, and completed-run preservation passed at both sizes. The full draft-status message remained obscured at both sizes, so the refinement does not yet meet the requested visibility criterion. The screenshot captures were inspected directly; AT-SPI also emitted cache-signature warnings, but returned the element names, text, states, and bounds used above.

Fresh evidence is in this directory under `25-*` (including startup/build notes, tree/state logs, and screenshots). No source, backlog, or project files were changed for this retest, and no commit was made.
