# Saved terminal selector Space fix — fresh native Wayland retest

Date: 2026-12-08

## Result

P2 #57 passes the fresh native retest. At both 1000×700 and 1256×756, four separately injected Space presses from a focused Battery positive selector advanced exactly once per press:

`Battery positive → Battery negative → Load A → Load B → Battery positive`

Every transition has a separate AT-SPI snapshot. An explicit Space key-down/up pair also advanced the selector once at 1256×756. The neighboring **Measurement target mode** button likewise advanced Other route → XYZ coordinate once at each size; a separate explicit Space down/up pair passed at 1256×756. No mode double-toggle was reproduced.

The Battery positive measurement remained visible beside the target at both sizes: **0.13 m** (shown as **13 cm** in the UI). Its visible warning says distance cannot prove contact/connectivity. AT-SPI exposes the full-precision SI distance and the point-to-point caveat.

## Input and focus checks

- At both sizes, Tab from the saved-terminal selector focused **Measure**; Shift+Tab returned focus to the selector. Focus remained on the selector across each Space advance. Activating the mode button with Space moved focus to the XYZ X-coordinate field.
- One injected pointer click advanced Battery positive to Battery negative at each size. The before/after snapshots show one transition.
- Enter was attempted while the selector had focus using both Hyprland `send_shortcut Enter` and an explicit Enter key-down/up pair at 1000×700, and `send_shortcut Enter` at 1256×756. None changed the selected anchor. Since this native synthetic input path did not activate Enter, this is recorded as an input limitation, not as a verified application defect. TestPlatform has separate Enter coverage. No physical keyboard, pointer, or trackpad input was used.
- AT-SPI names, descriptions, focus state, and actions were inspected. Orca speech output was not tested.

The native window was a Wayland client (`xwayland=false`) on Hyprland 0.57.2, with `WAYLAND_DISPLAY=wayland-1`, scale 1, on the 3840×2160 HDMI-A-1 monitor. The fixture was opened in a temporary Workbench on workspace 3. The original Chrome and Ghostty windows remained open on workspaces 2 and 1.

## Evidence

- Compact measured result and warning: [measured-battery-positive-1000.png](measured-battery-positive-1000.png), [AT-SPI snapshot](measured-battery-positive-1000.json).
- Compact isolated selector sequence: [Battery negative](space-1-battery-negative-1000.json), [Load A](space-2-load-a-1000.json), [Load B](space-3-load-b-1000.json), [Battery positive](space-4-battery-positive-1000.json).
- Compact mode button: [Other route before Space](mode-other-route-before-space-1000.json), [XYZ after one Space](mode-after-one-space-1000.json).
- Wide measured result and warning: [measured-battery-positive-1256.png](measured-battery-positive-1256.png), [AT-SPI snapshot](measured-battery-positive-1256.json).
- Wide isolated selector sequence: [Battery negative](space-1-battery-negative-1256.json), [Load A](space-2-load-a-1256.json), [Load B](space-3-load-b-1256.json), [Battery positive](space-4-battery-positive-1256.json). A separate explicit Space down/up result is captured in [explicit-space-down-up-1256.png](explicit-space-down-up-1256.png) and its [snapshot](explicit-space-down-up-1256.json).
- Wide mode button: [Other route before Space](mode-other-route-before-space-1256.json), [XYZ after one Space](mode-after-one-space-1256.json), and the explicit down/up [snapshot](mode-after-raw-space-1256.json).
- Pointer and focus evidence: [compact pointer result](pointer-target-battery-negative-1000.png), [wide pointer result](pointer-target-1256.png), [compact Tab](focus-after-tab-1000.json), [compact Shift+Tab](focus-after-shift-tab-correct-1000.json), [wide Tab](focus-tab-measure-1256.json), and [wide Shift+Tab](focus-shift-tab-selector-1256.json).
- Exact injected input sequence: [input-log.jsonl](input-log.jsonl). Compact and wide screenshots and complete accessible-tree snapshots are included in this directory.

## State invariance and restoration

After loading the disposable fixture, the four saved terminal symbol descriptions, project title, simulation status (`Project opened · next run starts at t = 0 s`), and unavailable result/energy metrics matched before and after both selector sequences. No Save, Run, or Single Step input was issued. The machine-readable comparison is [state-comparison.json](state-comparison.json).

The temporary Workbench was closed. Workspace 2 and the original Chrome window were restored as focused; workspace 1 and Ghostty remained present. The cursor, monitor, input devices, Hyprland config hash, and config-error list match the captured baseline. The clipboard is empty; toolkit accessibility, screen-reader preference, AT-SPI enabled state, bus service, and registry process were restored to their baseline disabled/inactive state. See [restoration-check.json](restoration-check.json), [baseline desktop](desktop-before.png), and [restored desktop](desktop-restored.png). Chrome's live page title updated while the review ran; its PID, address, and focused workspace stayed the same.

## Limitations

All keyboard and pointer events were injected through Hyprland into the native Wayland client. No physical hardware input was claimed. Enter delivery was inconclusive through these injected paths, and no screen-reader speech check was performed. No application defect remains verified by this retest; no additional backlog task was filed.
