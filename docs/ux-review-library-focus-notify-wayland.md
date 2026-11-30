# Library keyboard focus — native Wayland review

**Date:** 2026-11-29<br>
**Compositor:** Hyprland 0.57.2<br>
**Display:** HDMI-A-1, 3840×2160 at scale 1 and 30 Hz<br>
**Workbench client area:** 1000×700<br>
**Surface:** native Wayland (`xwayland=false`)

## Setup

- Built and launched the current worktree with `prototypes/workbench-ui/run.sh` on isolated workspace 3, with `DISPLAY` unset. The test process was PID 59740; the original clients on workspaces 1 and 2 remained in place.
- Used the built-in example only. No project file was opened, edited, or saved.
- Sent real Tab, Shift+Tab, and Return key events using the signed `wtype` binary extracted under `/tmp/electrocad-wtype`. The clipboard was empty before the review.

## Results

- **Load focus passes.** After keyboard traversal reached Load and the UI settled for 2.5 seconds, the complete cyan focus outline, including its lower edge, was inside the Library viewport. See [Load focused](ux-evidence/library-focus-notify-wayland/load-focused.png). This resolves the compact clipping found in earlier attempts.
- **Other role focus passes.** Battery, Outbound, and Return showed complete focus outlines. See [Battery](ux-evidence/library-focus-notify-wayland/battery-focused.png), [Outbound](ux-evidence/library-focus-notify-wayland/outbound-focused.png), and [Return](ux-evidence/library-focus-notify-wayland/return-focused.png).
- **Material actions pass.** Copper and Aluminum `Copy refs` each received visible keyboard focus in the scrolled Library panel. Return activated each action; the one-line statuses read “Copper refs copied” and “Aluminum refs copied.” `wl-paste` confirmed the corresponding profile name and stable ID. See [Copper focus](ux-evidence/library-focus-notify-wayland/copper-copy-focused.png), [Copper status](ux-evidence/library-focus-notify-wayland/copper-copy-status.png), [Aluminum focus](ux-evidence/library-focus-notify-wayland/aluminum-copy-focused.png), and [Aluminum status](ux-evidence/library-focus-notify-wayland/aluminum-copy-status.png).
- **Pointer no-jump was not repeated.** `ydotool`, `dotool`, and `wlrctl` are unavailable for pointer injection. The prior [two-size Wayland follow-up](ux-review-library-focus-scroll-wayland-followup.md) verified pointer clicks did not jump the panel at 1000×700 and 1600×1000.

## Cleanup and limits

Closed only the temporary test process, restored workspace 2, and confirmed the original four clients remained on workspaces 1 and 2. Cleared the clipboard back to empty. The monitor remained at scale 1. This review does not test screen-reader output, high-DPI transitions, or pointer behavior independently.

## Evidence

- [Baseline](ux-evidence/library-focus-notify-wayland/compact-baseline.png)
- [Library selected](ux-evidence/library-focus-notify-wayland/library-open.png)
- [Battery role focus](ux-evidence/library-focus-notify-wayland/battery-focused.png)
- [Outbound role focus](ux-evidence/library-focus-notify-wayland/outbound-focused.png)
- [Return role focus](ux-evidence/library-focus-notify-wayland/return-focused.png)
- [Load role focus after 2.5 seconds](ux-evidence/library-focus-notify-wayland/load-focused.png)
- [Copper and Aluminum Copy refs focus and status](ux-evidence/library-focus-notify-wayland/copper-copy-focused.png), [Copper status](ux-evidence/library-focus-notify-wayland/copper-copy-status.png), [Aluminum focus](ux-evidence/library-focus-notify-wayland/aluminum-copy-focused.png), [Aluminum status](ux-evidence/library-focus-notify-wayland/aluminum-copy-status.png)
