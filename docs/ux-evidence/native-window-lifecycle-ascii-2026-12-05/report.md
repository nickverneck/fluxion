# Native window identity and title lifecycle verification

**Tested:** 2026-12-05 (America/New_York)
**Binary:** `prototypes/workbench-ui/target/release/electrocad-workbench-prototype`
**SHA-256:** `ba8ed1e1fc1f5200be67d9b68f72ddb3f518c45b43fcb61493191dd7e0dffeb8`

## Result

Wayland startup identity, title updates after a name edit, and title updates after opening a project all passed. X11 startup `WM_CLASS`, `WM_NAME`, and `_NET_WM_NAME` passed with the ASCII separator. X11 runtime rename and a New-project transition remain unverified.

## Native Wayland

Hyprland identified the app as native Wayland (`xwayland=false`) with app ID/class `com.electrocad.workbench` and startup title `ElectroCAD - 48 V discharge bench`. Editing the Project Name field to `Wayland Lifecycle` changed the title to `ElectroCAD - Wayland Lifecycle` while preserving the app ID.

The project path field was set to `/tmp/electrocad-title-open-test.json` and Enter opened the unsaved-changes confirmation. The prompt said “Unsaved design changes will be replaced. Continue?” Selecting **Replace** loaded the V1 fixture and changed the native title to `ElectroCAD - Opened title fixture`. The fixture remained unchanged (SHA-256 `c6cba39122900f56f118a78486fa360044d5154ef069a2bc8ff4a4ea3872cf59`). No project was saved and no simulation was run.

Canonical evidence: `wayland-final2-startup.json` and `wayland-final2-startup.png`; `wayland-renamed-client.json` and `wayland-renamed.png`; `wayland-confirmation-client.json` and `wayland-open-confirmation.png`; `wayland-opened-client.json` and `wayland-opened.png`.

## Isolated X11

The same release binary ran in Xvfb `:99` at 1280×800×24 with `WAYLAND_DISPLAY` unset. At startup, `WM_CLASS(STRING)` contained `com.electrocad.workbench` for both instance and class. `WM_NAME(STRING)` and `_NET_WM_NAME(UTF8_STRING)` both read `ElectroCAD - 48 V discharge bench`. The ASCII ` - ` separator therefore avoids the legacy `WM_NAME` mojibake observed with a Unicode dash.

An XTest runtime-edit attempt did not change the title. The XTest helper used local coordinate `(145,158)`, which was guessed and not confirmed from an Xvfb screenshot as the Project Name field; it may have targeted another control. X11 runtime title changes are therefore **unverified**, not a product failure. Startup properties are in `x11-startup-properties.txt` and `x11-window-id.txt`; `x11-renamed-properties.txt` records that the unverified attempt left the title unchanged. Xvfb logged a Mesa DRI3 warning, but the window and requested X properties were available.

## Remaining scope

The current UI exposes `NEW PROJECT` / `New project` as project-state labels; source contains no New-project action or confirmation flow. Therefore a New transition cannot be exercised until that action exists. The real Open/Replace transition is covered above.

## Cleanup

The Wayland app and Xvfb were closed without saving. Hyprland is back on workspace 1 with cursor `(1561,782)`, HDMI-A-1 at 3840×2160@30 Hz and scale 1, and the original Ghostty client only. Parsed baseline and cleanup snapshots compare equal for `clients`, `monitors`, `workspace`, and cursor. `cleanup-xvfb-processes.txt` and `cleanup-app-processes.txt` are empty. No persistent display setting was changed.

Wayland interactions used synthetic Hyprland input; physical mouse/keyboard input was not tested. The directory includes the detailed state JSON, screenshots, logs, input scripts, fixture/binary/source digests, and this report. `sha256-manifest.txt` covers every regular file in the directory except itself.
