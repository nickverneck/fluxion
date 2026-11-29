# Command palette UX review — round 1

**Date:** 2026-11-29  
**Scope:** hands-on review of the prototype command palette under Hyprland native Wayland. No application source was changed.

## Setup and restoration

- Hyprland 0.57.2, output `HDMI-A-1`, 3840×2160 at scale 1 and 30 Hz.
- Current source was built with Rust 1.97.1 in `target/workbench-ui`; the review process was PID 10781.
- The app had `WAYLAND_DISPLAY=wayland-1`, `DISPLAY` unset, and Hyprland reported `xwayland=false`.
- The review used a separate ElectroCAD process on temporary workspace 3. The window was floated at 1000×700, then 1600×1000. The pre-existing workbench and Ghostty on workspace 1 and Chrome windows on workspace 2 were not moved or closed.
- The temporary process was closed, the active workspace returned to 1, all original client geometries remained unchanged, and the monitor remained at scale 1.

## Results

| Check | Result |
|---|---|
| Native Wayland launch | Passed; the reviewed process was not Xwayland. |
| 1000×700 layout | Passed; the header button and viewport remained visible. The command dialog fit its ten-command list and displayed a visible focus outline on the query field. |
| `Ctrl+Shift+P` | Passed to open the palette. The dialog displayed all ten current commands and visible explanations for unavailable ones. Toggling closed with the shortcut was not separately verified. |
| Text filtering | Passed for `reset` and `view`; the latter showed both Fit scene and Reset view. |
| Up/Down selection | Passed; Down moved the selected-row outline from Fit scene to Reset view. |
| Escape | Passed using the Escape key. A settled capture showed the dialog closed and the workbench usable. |
| Keyboard focus and camera snap | Passed; Tab reached the +X snap control and Space changed the viewport to the +X edge-on view. This also confirms the basic focus-navigation route works on this Wayland surface. |
| 1600×1000 resize | Passed; the viewport redrew. The full command list remained centered and unclipped at this size. Escape closed the palette. |
| Enter command dispatch | **Not verified.** After filtering to Reset view, a synthetic Enter did not produce an observable camera reset; after the transient capture, the palette remained open with the query. No command execution is claimed. |
| Header Commands button | Pointer activation was not tested. Keyboard activation was not reached; it sits after many existing controls in the tab order. |
| Running simulation availability | Not tested. The idle palette visibly explained that Pause is available only while running and that Cancel needs an active or paused simulation. Save/Open disabled reasons during a run, active Pause/Cancel, and resumable-session transitions remain unverified. |
| No-match search state | Not tested. |
| High DPI and screen reader | Not tested. The output remained at scale 1. |

Unavailable commands retain visible reason text and include that reason in their accessible name and description. The pinned GPUI 1.25.203 API does not expose a disabled-state builder for these `div` list rows; native screen-reader announcement behavior was not tested.

## Captures

The captures show the client surface only.

![Workbench at 1000×700](ux-evidence/command-palette-round1/workbench-1000x700.png)

![Palette with all commands and idle availability reasons](ux-evidence/command-palette-round1/palette-empty-1000x700.png)

![Filtered view commands with Reset view selected after Down](ux-evidence/command-palette-round1/palette-view-down-1000x700.png)

![Keyboard-focused +X snap after Space activation](ux-evidence/command-palette-round1/focus-camera-plus-x-1000x700.png)

![Workbench resized to 1600×1000](ux-evidence/command-palette-round1/workbench-1600x1000.png)

![Full palette at 1600×1000](ux-evidence/command-palette-round1/palette-1600x1000.png)

![Workbench after Escape closed the 1600×1000 palette](ux-evidence/command-palette-round1/palette-escape-1600x1000.png)

## UX findings and follow-up

- The palette is centered and legible at both tested sizes. At the compact size the complete list fills most of the dialog height but remains visible; at 1600×1000 it has generous surrounding space.
- Keyboard filtering, selected-row indication, Escape, and a viewport camera action worked on native Wayland.
- Continue UX validation for header-button activation, Enter dispatch, no-match feedback, running and paused command states, and screen-reader semantics. Keep high-DPI and sustained display-pacing checks under P1 #4/#11.

**Result:** the keyboard palette has a useful initial native-Wayland interaction path and responsive layout at 1000×700 and 1600×1000. P1 #5 remains open for the unverified interactions above and the component/material library.
