# Independent focus-boundary retest — P1 #11

Date: 2026-11-30

## Setup and result

Rebuilt with `cargo +1.97.1 build --manifest-path prototypes/workbench-ui/Cargo.toml` and launched the resulting binary on Hyprland workspace 3. The executable timestamp (2026-11-30 00:27 UTC) was later than the current `main.rs` timestamp (2026-11-29 23:54 UTC). Hyprland reported the test client as native Wayland (`xwayland=false`) at 3840×2160. Tab events were sent through a temporary evdev virtual keyboard; screenshots show the rendered focus state after each event.

The rebuilt app showed Battery focused at startup. The requested transitions reproduced:

1. Shift+Tab: Battery → Library — [starting Battery](ux-evidence/workbench-p1-11-hierarchy-accessibility/critic-00-start-battery.png), [Library focused](ux-evidence/workbench-p1-11-hierarchy-accessibility/critic-01-shift-tab-library.png).
2. Tab: Library → Battery — [Battery focused](ux-evidence/workbench-p1-11-hierarchy-accessibility/critic-02-tab-battery.png).
3. Tab through the hierarchy: Battery → Outbound wire → Return wire → Load — [Outbound](ux-evidence/workbench-p1-11-hierarchy-accessibility/critic-03-tab-outbound.png), [Return](ux-evidence/workbench-p1-11-hierarchy-accessibility/critic-04-tab-return.png), [Load](ux-evidence/workbench-p1-11-hierarchy-accessibility/critic-05-tab-load.png).
4. Tab: Load → Fit scene; Shift+Tab: Fit scene → Load — [Fit scene focused](ux-evidence/workbench-p1-11-hierarchy-accessibility/critic-06-tab-fit-scene.png), [Load focused](ux-evidence/workbench-p1-11-hierarchy-accessibility/critic-07-shift-tab-load.png).

The requested boundaries passed in this retest against the rebuilt client. Full-cycle Tab wrap and Tab after pointer-activating the Battery shortcut were not tested. Screen-reader discovery and actions remain unverified because Orca/AT-SPI are unavailable in the environment.

## Follow-up UX observation

The selected Battery row and a keyboard-focused hierarchy row both use the teal outline. Focus is thicker, but the visual distinction relies on a one-pixel border-weight change; for example, the Battery and Outbound rows both appear outlined in the Outbound capture. Consider adding a second focus cue, such as a distinct focus tint or inset marker, so selection and keyboard focus are easier to tell apart at normal viewing size.

## Cleanup

No project was saved and the clipboard was not used. I closed only the workspace-3 test client, restored workspace 2 as active, and confirmed the existing clients on workspaces 1 and 2 remained present.
