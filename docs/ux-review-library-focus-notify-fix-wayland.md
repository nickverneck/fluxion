# Library focus reveal — post-scroll repaint

**Date:** 2026-11-29<br>
**Compositor:** Hyprland 0.57.2<br>
**Display:** HDMI-A-1, 3840×2160 at scale 1 and 30 Hz<br>
**Workbench client area:** 1000×700<br>
**Surface:** native Wayland (`xwayland=false`)

## Setup

- Ran the workbench on isolated workspace 3. The original clients on workspaces 1 and 2 remained in place.
- Sent real keyboard events with `/tmp/electrocad-wtype/usr/bin/wtype`, pausing one second between keys. The route entered Library, traversed Battery, Outbound, Return, and Load, then waited two seconds before capture.
- Used the built-in example. No project was opened, edited, or saved, and no Library action was activated.

## Result

- **Pass: Load focus is fully visible.** The complete cyan 2 px focus outline is inside the Library viewport after the scroll settles. See [Load focused after repaint](ux-evidence/library-focus-notify-fix/load-focused-after-notify.png).
- The scroll anchor updates the scroll handle after the current frame is painted. The implementation now notifies the view on the following frame so the renderer paints the updated offset. This fixed the stale visible position; repeating the anchor request alone did not.
- This is the first successful compact-size check after the earlier direct-anchor and retry attempts. The earlier failures remain documented in the [direct-key retest](ux-review-library-focus-direct-wayland.md) and [scroll-height retest](ux-review-library-scroll-height-wayland.md).

## Cleanup and limits

The test app was closed and Hyprland returned to workspace 2. Workspace 3 has no remaining client. No project or clipboard action was performed. This pass tested keyboard focus at 1000×700; it did not repeat wide-size behavior, pointer interaction, or screen-reader output. An independent UX review is still in progress.
