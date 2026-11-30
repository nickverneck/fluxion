# Library role focus ring — direct-key Wayland retest

**Date:** 2026-11-29<br>
**Compositor:** Hyprland 0.57.2<br>
**Display:** HDMI-A-1, 3840×2160 at scale 1<br>
**Workbench client area:** 1000×700<br>
**Surface:** native Wayland (`xwayland=false`)

## Setup

- Rebuilt and launched the current worktree through `prototypes/workbench-ui/run.sh`; moved the temporary window to workspace 3 and set its client size to 1000×700. The existing clients on workspaces 1 and 2 were not moved or closed.
- The first review's Hyprland `send_shortcut` path did not visibly deliver Tab/Return. For this retest, the Arch `wtype` 0.4-2 package was downloaded to `/tmp`, its detached package signature was checked with `pacman-key` and reported Good, and the binary was run without installing the package system-wide. `wtype -k Tab` visibly moved focus from Battery to Outbound.
- Used the built-in example only. No project was opened or saved. The clipboard was initially empty and no Copy refs action was activated in this pass.

## Results

- **Return conductor role passes.** Tab traversal focused Return and scrolled its control into view. After a two-second delay the complete bright 2px focus border was visible. See [Return focused after delay](ux-evidence/library-focus-ring-wayland-retry/compact-wtype-return-delayed.png).
- **Load role still fails P1 #30.** The next Tab focused Load, and its upper cyan focus border was visible. After a two-second delay the lower border remained clipped by the Library viewport. The per-role anchor did not bring the whole Load control into view. See [Load focused after delay](ux-evidence/library-focus-ring-wayland-retry/compact-wtype-load-delayed.png) and [the Return-to-Load transition](ux-evidence/library-focus-ring-wayland-retry/compact-wtype-load-first.png).
- **Battery/Outbound movement is mixed.** Entering Library and focusing Battery left its control partly clipped after a delayed frame. Moving focus to Outbound brought the Battery card fully into view while Outbound remained near the viewport edge. See [Battery first frame](ux-evidence/library-focus-ring-wayland-retry/compact-wtype-library-battery.png), [Battery after delay](ux-evidence/library-focus-ring-wayland-retry/compact-wtype-library-battery-delayed.png), and [Outbound after delay](ux-evidence/library-focus-ring-wayland-retry/compact-wtype-library-outbound-delayed.png).
- Copy refs and pointer scroll stability were not repeated. The previous [two-size follow-up](ux-review-library-focus-scroll-wayland-followup.md) verified keyboard-visible Copy refs, correct clipboard content, one-line status text, and no pointer-driven scroll jump at 1000×700 and 1600×1000.

## Follow-up

P1 #30 remains open. Adjust the scroll reveal so every focused role control, especially Load at the compact viewport boundary, is fully visible with its complete focus ring. The focus ring styling itself is now visible on an unselected role; the remaining failure is the clipped control position. Repeat the delayed Load check and preserve the already-verified Copy refs and pointer behavior.

## Cleanup and limits

The temporary test app was closed. Hyprland returned to workspace 2; original clients on workspaces 1 and 2 remained present. The clipboard remained empty. The wtype package remains only under `/tmp/electrocad-wtype` and was not installed system-wide. This pass covered only 1000×700 at scale 1; it did not repeat screen-reader, high-DPI, Copy refs, or pointer checks.

## Evidence

- [Baseline](ux-evidence/library-focus-ring-wayland-retry/compact-wtype-baseline.png)
- [Tab focus on Outbound](ux-evidence/library-focus-ring-wayland-retry/compact-wtype-tab-01.png)
- [Library Battery role](ux-evidence/library-focus-ring-wayland-retry/compact-wtype-library-battery.png)
- [Outbound role after delayed capture](ux-evidence/library-focus-ring-wayland-retry/compact-wtype-library-outbound-delayed.png)
- [Return role after delayed capture](ux-evidence/library-focus-ring-wayland-retry/compact-wtype-return-delayed.png)
- [Load role after delayed capture](ux-evidence/library-focus-ring-wayland-retry/compact-wtype-load-delayed.png)
