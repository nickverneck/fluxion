# Library scroll: native Wayland review

Date: 2026-12-08

Source: `8532c4843e57078ea3e8450d1ea9bffce08a955b`

Runtime and device details: [environment.txt](environment.txt)

## Result

The Library scroll area responds to injected high-resolution wheel events in the native Hyprland Wayland Workbench. At both 1000×700 and 1256×756, downward scrolling reached the lower Aluminum material details and its `Full details` / `Copy refs` actions. Upward scrolling returned the Library to the top. The visible `More below · scroll or Tab` cue is present while the content overflows.

| Window | Downward wheel input | Lower content visible | Return to top |
|---|---:|---|---:|
| 1256×756 | 6 + 18 notches | Aluminum valid temperature range, reference resistivity, temperature coefficient, and actions | 30 notches up |
| 1000×700 | 32 notches | Aluminum temperature coefficient and both actions | 32 notches up |

Captures show the content before, at the lower Aluminum section, and after returning to the top:

- 1256×756: [top](1256-library-top-pointer.png), [after initial six notches](1256-library-after-down-06.png), [lower Aluminum details](1256-library-lower-aluminum.png), [returned top](1256-library-returned-top-pointer.png).
- 1000×700: [top](1000-library-top-pointer.png), [lower Aluminum details](1000-library-lower-aluminum.png), [returned top](1000-library-returned-top-pointer.png).

The injected wheel sequence visibly changed only the Library content. Pixel comparisons use unscaled RGBA screenshot crops. For the top-versus-lower captures, the Library crop changed by 25,510 pixels at 1256×756 and 16,098 pixels at 1000×700. The viewport, selected Battery heading, project header, and simulation/energy footer each had zero differing pixels at both sizes. The Library crop and those four protected regions were pixel-identical between the initial top and returned-to-top captures. Full crop coordinates and hashes are in [pixel-comparisons.json](pixel-comparisons.json):

| Window | Library crop | Viewport crop | Battery heading | Project header | Simulation and energy footer |
|---|---|---|---|---|---|
| 1256×756 | `(10,234)–(235,533)` | `(236,56)–(956,533)` | `(965,56)–(1246,175)` | `(0,0)–(430,54)` | `(0,543)–(1256,756)` |
| 1000×700 | `(10,234)–(170,481)` | `(176,56)–(778,481)` | `(784,56)–(994,194)` | `(0,0)–(350,54)` | `(0,487)–(1000,700)` |

The Battery role stayed selected; the `48 V discharge bench` project header, Ready status, blank run ID and measurements, and empty results/energy state remained unchanged. The viewport crop was pixel-identical before, during, and after scrolling, so the camera did not move.

## Input method and limits

The app ran as a native Wayland client (`xwayland=false`) on workspace 3 at exact client sizes 1000×700 and 1256×756. The Library tab click and pointer placement used Hyprland Lua cursor/button dispatch. The wheel itself used Python `python-evdev` `UInput` through `/dev/uinput`, creating a transient device named `ElectroCAD UX Critic Virtual Wheel`. Each emitted event was `EV_REL / REL_WHEEL_HI_RES` at ±120 with a 120 ms interval. The pointer was over the Library content at global `(250,530)` (window-local `(150,430)`) for the wheel sequences. The [input log](input-log.jsonl) records the exact events, transient `/dev/input/event25` node, captures, and window state.

This is injected compositor input, not physical mouse or trackpad input. No physical wheel event was observed. The physical Razer Viper Ultimate appears as `/dev/input/event20`, owned by `root:input` with mode 0660; the current user is not in the `input` group. The injected device does not remain in Hyprland’s persistent device inventory after its short-lived sequence, but the target Workbench content changed as captured. The physical-device acceptance item at [backlog.md](../../backlog.md) remains open. No scroll defect was reproduced, so no new defect task was added.

The read-only AT-SPI snapshot found no Workbench node; only `xdg-desktop-portal-gtk` was registered. Toolkit accessibility and screen-reader settings were both false, and neither setting was changed. See [accessibility-state.json](accessibility-state.json). No source changes or application test suite runs were part of this UI review.

## Restoration

The review Workbench was closed. Workspace 3 and the temporary virtual input device were removed. Ghostty on workspace 1, Chrome active on workspace 2, original client geometry, and cursor `(353,294)` match the pre-launch desktop snapshot. [restoration-checks.json](restoration-checks.json) records the field-by-field comparison; all checks pass.

Evidence checksums are listed in [SHA256SUMS](SHA256SUMS).
