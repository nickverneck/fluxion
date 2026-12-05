# Native application identity and window title verification

**Date:** 2026-12-05 (America/New_York)
**App:** ElectroCAD Workbench release binary built from the current source
**Wayland:** Hyprland 0.57.2, native Wayland (`xwayland=false`), HDMI-A-1 3840×2160 at 30 Hz, scale 1
**X11:** isolated Xvfb `:99`, screen 1280×800×24, no window manager

## Wayland

At startup Hyprland reported class/app ID `com.electrocad.workbench` and title `ElectroCAD — 48 V discharge bench`. The same client remained native Wayland. I focused the visible Project Name field, selected its contents, and typed `wayland test`; after the next render Hyprland reported title `ElectroCAD — wayland test` while the app ID remained unchanged. The before/after client records and screenshots are `clients-wayland-initial.json`, `clients-wayland-renamed.json`, `wayland-initial.png`, and `wayland-renamed.png`.

The project name edit remained unsaved. No simulation ran and no project file was saved. The Path field was expanded while considering an Open-flow check, but no project was opened; live New/Open title transitions remain unverified.

## X11

With `WAYLAND_DISPLAY` unset and `DISPLAY=:99`, the same release binary opened in the isolated X server. A direct Xlib tree/property query found ElectroCAD window `0x200001`; `WM_CLASS` contains both instance and class `com.electrocad.workbench`, and `_NET_WM_NAME` is `ElectroCAD — 48 V discharge bench` as UTF8_STRING. The exact `xprop` output is in `x11-initial-properties.txt`; `x11-window-id.txt` records the XID/display. X11 runtime title change was not exercised.

## Cleanup and limits

Both Workbench processes and Xvfb were closed without saving. Hyprland was restored to workspace 1, cursor `(1561,782)`, HDMI-A-1 3840×2160 at 30 Hz and scale 1, with the original Ghostty client only. See `monitor-after.json`, `workspaces-after.json`, `cursor-after.txt`, and `clients-after.json`. This validates Linux startup identity/title on Wayland and X11 plus the Wayland rename path; it does not validate live New/Open transitions or X11 title changes after rename.

All archived evidence files are covered by `sha256-manifest.txt`.
