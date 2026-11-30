# Library feedback and Load focus — native Wayland follow-up

**Date:** 2026-11-29<br>
**Compositor:** Hyprland 0.57.2<br>
**Display:** HDMI-A-1, 3840×2160 at scale 1 and 30 Hz<br>
**Workbench sizes:** 1000×700 and 1600×1000 px client area<br>
**Surface:** native Wayland (`xwayland=false`)

## Setup

- Rebuilt and launched the current source with `prototypes/workbench-ui/run.sh` on workspace 3. The original clients on workspaces 1 and 2 stayed in place.
- Used the built-in example only. No project was opened, edited, or saved; `electrocad.json` was not created.
- At 1000×700, used keyboard focus to reach the Library tab, activated it with Return, then used Tab to reach the Battery, Outbound, Return, and Load role links. I waited two seconds after focusing Load before capturing.
- Exercised Copper and Aluminum `Copy refs` at both sizes. Clipboard contents matched the selected material profile references. The clipboard was empty before the session and cleared afterward.

## Results

- **Compact Load role focus remains partly clipped.** After tabbing to Load and waiting two seconds, the “Load” label and the top and side portions of its focus outline were visible, but the outline’s lower edge extended past the Library scroll viewport. The delayed frame did not change the scroll position. The panel did scroll while moving through the earlier roles, but it did not bring the complete Load control into view. See [Load role after delayed redraw](ux-evidence/library-focus-scroll-wayland-followup/compact-library-role-load-delayed.png). Keep P1 #30 open; the complete-focus-reveal acceptance criterion is not met.
- **Copy feedback stays on one line at both sizes.** The green status reads “Copper refs copied” or “Aluminum refs copied” without wrapping at 1000×700 and 1600×1000. The corresponding full reference text was present on the clipboard after each activation. See [compact Copper](ux-evidence/library-focus-scroll-wayland-followup/compact-copper-copy-status.png), [compact Aluminum](ux-evidence/library-focus-scroll-wayland-followup/compact-aluminum-copy-status.png), [wide Copper](ux-evidence/library-focus-scroll-wayland-followup/wide-copper-copy-status.png), and [wide Aluminum](ux-evidence/library-focus-scroll-wayland-followup/wide-aluminum-copy-status.png).

## Follow-up

P1 #30 remains unchecked because the compact Load role is not fully revealed. Adjust the keyboard scroll behavior so the entire focused control, including its focus outline, fits inside the active Library viewport. Then repeat the native 1000×700 Load focus check with a delayed capture. The concise Copy status check passes at both tested sizes. This review does not complete the broader keyboard and accessibility scope tracked by P1 #11.

## Cleanup and limits

The test app was closed, Hyprland returned to workspace 2, and the monitor remained at scale 1. The four original clients on workspaces 1 and 2 remained present at their original positions and sizes. The clipboard was restored to its initial empty state. This review covered one native Wayland session and one display scale; high-DPI transitions and screen-reader output were not tested.

## Additional evidence

- [Compact baseline](ux-evidence/library-focus-scroll-wayland-followup/compact-baseline.png)
- [Library tab focused before selecting it](ux-evidence/library-focus-scroll-wayland-followup/compact-back-to-tab.png)
- [Battery role focus after the delayed frame](ux-evidence/library-focus-scroll-wayland-followup/compact-library-role-battery-delayed.png)
- [Outbound role after tab navigation scrolled the panel](ux-evidence/library-focus-scroll-wayland-followup/compact-library-role-outbound.png)
- [Wide Aluminum status](ux-evidence/library-focus-scroll-wayland-followup/wide-aluminum-copy-status.png)
