# Library scroll-height fix — native Wayland review

**Date:** 2026-11-29<br>
**Compositor:** Hyprland 0.57.2<br>
**Display:** HDMI-A-1, 3840×2160 at scale 1<br>
**Workbench client area:** 1000×700<br>
**Surface:** native Wayland (`xwayland=false`)

## Setup

- Built and launched the current worktree through `prototypes/workbench-ui/run.sh` on workspace 3. The test process was PID 50649 and its client area was set to 1000×700.
- Used the signed Arch `wtype` 0.4-2 package extracted to `/tmp/electrocad-wtype` to send real Tab, Shift+Tab, and Return key events. It was not installed system-wide.
- The built-in example was used. No project was opened or saved. The clipboard was initially empty; Copy refs was activated once and the clipboard was cleared back to empty after capture.
- Screenshots are cropped to the 1000×700 application window.

## Results

- **Return conductor passes.** Tab focused the Return link; after a two-second delay its complete 2px cyan focus ring was visible inside the Library viewport. See [Return after delay](ux-evidence/library-scroll-height-wayland/focus-10-return-delayed.png).
- **Load still fails P1 #30.** Tab focused Load; the upper cyan focus ring appeared, but its lower border remained clipped after a two-second delay. The new `.flex_none()` scroll-content wrapper did not provide enough reveal. See [Load after delay](ux-evidence/library-scroll-height-wayland/focus-12-load-delayed.png) and [Load after Shift+Tab back](ux-evidence/library-scroll-height-wayland/focus-14-load-reverse-delayed.png).
- **The other role transitions remain inconsistent.** Battery was partly clipped after entering Library; moving focus to Outbound brought Battery into view while Outbound itself remained at the lower edge. See [Battery after delay](ux-evidence/library-scroll-height-wayland/focus-06-battery-delayed.png) and [Outbound after delay](ux-evidence/library-scroll-height-wayland/focus-08-outbound-delayed.png).
- **Copy refs remains operable by keyboard.** Tab reached Copper `Copy refs`; Return copied the references and showed the one-line “Copper refs copied” status. See [Copy refs focused](ux-evidence/library-scroll-height-wayland/focus-16-copyrefs-focus.png) and [status](ux-evidence/library-scroll-height-wayland/copyrefs-status.png). The clipboard was cleared back to its initially empty state after capture.
- Pointer activation was not repeated because this pass had keyboard injection only. Previous native Wayland checks at 1000×700 and 1600×1000 confirmed pointer activation does not jump the panel.

## Follow-up

P1 #30 remains open. The Library focus ring styling works and Return is fully revealed, but the scroller still leaves the focused Load lower edge outside the compact viewport. The `.flex_none()` root change did not fix the final role reveal. Diagnose the offset/visible-bounds calculation and retest with a delayed screenshot; preserve the passing Return and Copy refs behavior.

## Cleanup and limits

PID 50649 was closed. Hyprland returned to workspace 2, with original clients on workspaces 1 and 2 unchanged. The clipboard is empty. No project file was created. This pass covered 1000×700 at scale 1 only; pointer no-jump behavior, high-DPI behavior, and screen-reader output were not retested.

## Evidence

- [Initial view](ux-evidence/library-scroll-height-wayland/compact-baseline.png)
- [Tab focus on Outbound](ux-evidence/library-scroll-height-wayland/focus-01-outbound.png)
- [Library selected](ux-evidence/library-scroll-height-wayland/focus-04-library-selected.png)
- [Battery and Outbound traversal](ux-evidence/library-scroll-height-wayland/focus-06-battery-delayed.png), [Outbound](ux-evidence/library-scroll-height-wayland/focus-08-outbound-delayed.png)
- [Return focus](ux-evidence/library-scroll-height-wayland/focus-10-return-delayed.png)
- [Load focus](ux-evidence/library-scroll-height-wayland/focus-12-load-delayed.png)
- [Copy refs and status](ux-evidence/library-scroll-height-wayland/focus-16-copyrefs-focus.png), [status after activation](ux-evidence/library-scroll-height-wayland/copyrefs-status.png)
