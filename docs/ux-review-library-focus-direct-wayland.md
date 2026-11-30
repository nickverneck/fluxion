# Library focus reveal — direct-key Wayland retest

**Historical result:** This pass recorded the failure before the repaint notification fix. The follow-up at [library focus reveal — post-scroll repaint](ux-review-library-focus-notify-fix-wayland.md) confirms the Load focus ring is fully visible after the fix.

**Date:** 2026-11-29<br>
**Compositor:** Hyprland 0.57.2<br>
**Display:** HDMI-A-1, 3840×2160 at scale 1, 30 Hz<br>
**Workbench client area:** 1000×700<br>
**Surface:** native Wayland (`xwayland=false`)

## Setup

- Rebuilt the current worktree with `prototypes/workbench-ui/run.sh` and ran it on isolated workspace 3. The four original clients on workspaces 1 and 2 remained in place.
- Used the built-in example only. No project file was opened, edited, or saved.
- The clipboard was empty before the session. Real virtual-keyboard events came from `/tmp/electrocad-wtype/usr/bin/wtype`. After activating Library, Tab traversed the role links; each focus result was captured after a two-second delay.
- Copy refs was focused but not activated, so the clipboard remained empty.

## Results

- **Load still fails the full-visibility criterion.** After Tab reached Load and the UI settled for two seconds, its cyan focus outline remained clipped at the bottom of the Library viewport. P1 #30 remains open. See [Load focused](ux-evidence/library-focus-direct-wayland/load-focused.png).
- **Return passes.** Its complete cyan 2 px focus outline was visible after the two-second delay. See [Return focused](ux-evidence/library-focus-direct-wayland/return-focused.png).
- **Copy refs remains reachable and visible.** Tab reached Copper Copy refs, and its complete focused control was inside the viewport. This pass did not activate the button. See [Copper Copy refs focused](ux-evidence/library-focus-direct-wayland/copper-copy-focused.png).
- **Pointer no-jump behavior was not repeated.** No pointer injection utility was available in this environment. Prior native Wayland checks at 1000×700 and 1600×1000 recorded no pointer-driven scroll jump; see the [earlier focus-scroll review](ux-review-library-focus-scroll-wayland.md).

## Cleanup and limits

The workbench was closed and Hyprland returned to workspace 2. Workspace 3 has no remaining client; the four original clients on workspaces 1 and 2 remained at their recorded positions and sizes. The monitor stayed at scale 1, and the clipboard was empty. This pass did not test screen-reader output or repeat pointer interaction.

## Evidence

- [Baseline](ux-evidence/library-focus-direct-wayland/compact-baseline.png)
- [Battery focused](ux-evidence/library-focus-direct-wayland/battery-focused.png)
- [Outbound focused](ux-evidence/library-focus-direct-wayland/outbound-focused.png)
- [Return focused](ux-evidence/library-focus-direct-wayland/return-focused.png)
- [Load focused after two seconds](ux-evidence/library-focus-direct-wayland/load-focused.png)
- [Copper Copy refs focused](ux-evidence/library-focus-direct-wayland/copper-copy-focused.png)
