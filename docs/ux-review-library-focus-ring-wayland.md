# Library role focus ring — native Wayland input check

**Date:** 2026-11-29<br>
**Compositor:** Hyprland 0.57.2<br>
**Workbench client area:** 1000×700<br>
**Surface:** native Wayland (`xwayland=false`)

## Setup

- Built and launched the latest worktree source on workspace 3 as PID 48194, then floated it at 1000×700. The original ElectroCAD process (PID 1530) and clients on workspaces 1 and 2 were left untouched.
- Confirmed the initial clipboard was empty. No Copy refs action was activated and no project was opened or saved.
- Captured only the app window in the cropped evidence screenshots.

## Result

This pass is **inconclusive for Library role traversal**. The Hyprland shortcut route opened the command palette with Ctrl+Shift+P and closed it with Escape, but subsequent Tab and Return shortcuts produced no visible focus transition; the Commands opener did not show a visible focus ring after closing. Therefore this session did not establish focus on Load or Return, and it did not test Copy refs or pointer scroll stability. Do not use this pass as evidence that the latest focus-ring implementation passed or failed.

Evidence:

- [Initial 1000×700 window](ux-evidence/library-focus-ring-wayland/compact-window-baseline.png)
- [Palette opened by Ctrl+Shift+P](ux-evidence/library-focus-ring-wayland/compact-after-ctrl-shift-p.png)
- [Palette closed by Escape](ux-evidence/library-focus-ring-wayland/compact-after-escape-literal.png)
- [No visible focus transition after Tab](ux-evidence/library-focus-ring-wayland/compact-tab-from-commands.png)

The app was closed; Hyprland returned to workspace 2; original clients remained present; the clipboard remained empty.
