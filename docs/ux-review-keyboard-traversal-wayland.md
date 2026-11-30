# Workbench keyboard traversal — native Wayland UX review

**Date:** 2026-11-29<br>
**Compositor:** Hyprland 0.57.2<br>
**Display:** HDMI-A-1, 3840×2160 at scale 1 and 30 Hz<br>
**Workbench sizes:** 1000×700 and 1600×1000 px<br>
**Surface:** native Wayland (`xwayland=false`)

## Setup

- Launched the current workbench build on workspace 3. Existing windows on workspaces 1 and 2 were left in place.
- Started at the 1000×700 minimum client size, then resized the same floating window to 1600×1000.
- Used keyboard shortcuts sent to the focused Wayland client. No project was opened or saved, and no `electrocad.json` was created.
- The clipboard was empty before the test. It was cleared back to empty after checking Copy refs.

## Results

- **Initial focus and Project controls:** The initial visible focus outline was on the Battery hierarchy row. Tab moved to Outbound wire. Shift+Tab traversed backward through the Library and Design tabs to Commands and the Project controls. The Project Name, Path input, Save, Open, and Path/Hide controls all showed a visible outline when focused. Enter on Path expanded the path input and moved focus into it; Enter on Hide collapsed it and returned focus to the Path control. No field contents were changed.
- **Commands and focus restoration:** The Commands header was reached through Tab with a visible outline. Return opened the palette with Save project selected but did not dispatch Save; Escape closed the palette and restored the visible outline to Commands. No project file was created.
- **Design and Library tabs:** Tab moved from the Commands header to Design and then Library. Both tabs showed focus outlines, and Return selected Library.
- **Library profile action:** Tab reached the Copper `Copy refs` control, and Return activated it. `wl-paste` confirmed the copied text began with the Copper IACS profile name and stable ID. However, the left panel remained scrolled at the top. The focused `Copy refs` control was below the scroll viewport, so it had no visible focus outline at either 1000×700 or 1600×1000. The control could be activated by tab count but its keyboard focus could not be seen. See [compact Copy refs focus](ux-evidence/keyboard-traversal-wayland/keyboard-copy-refs-focus.png), [activation result](ux-evidence/keyboard-traversal-wayland/keyboard-copy-refs-activated.png), and [wide state](ux-evidence/keyboard-traversal-wayland/wide-copy-refs-state.png).
- **Other visible focus checks:** Project field/action focus is shown in the [Save](ux-evidence/keyboard-traversal-wayland/keyboard-save-focus.png), [Open](ux-evidence/keyboard-traversal-wayland/keyboard-open-focus.png), [Path input](ux-evidence/keyboard-traversal-wayland/keyboard-after-tab-path-action.png), and [Commands](ux-evidence/keyboard-traversal-wayland/keyboard-commands-tab-focus.png) captures. The [baseline](ux-evidence/keyboard-traversal-wayland/compact-baseline.png) and [first Tab](ux-evidence/keyboard-traversal-wayland/compact-tab-01.png) show initial hierarchy focus and its next stop.

## Follow-up

Add [P1 #30](backlog.md): when Tab moves focus into scrollable Design/Library content, scroll the correct panel so the focused control is visible. Recheck profile actions at compact and wide sizes and confirm visible feedback after Copy refs. This pass verifies focus and activation, not screen-reader announcements. P1 #11 remains open for screen-reader behavior, broader accessible-state checks, and the rest of its validation scope.

## Cleanup and limits

Closed the test app, returned Hyprland to workspace 2, and confirmed the monitor remained at scale 1. The original four clients on workspaces 1 and 2 remained present at their original positions and sizes. The clipboard was restored to empty. This pass covered one native Wayland session and one monitor scale; high-DPI transitions and screen-reader output were not tested.
