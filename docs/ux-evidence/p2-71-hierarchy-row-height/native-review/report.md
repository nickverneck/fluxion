# P2 #71 native Wayland retest

## Scope and build identity

Retested the frozen release build under Hyprland 0.57.2 on native Wayland (`WAYLAND_DISPLAY=wayland-1`, client `xwayland=false`). The frozen source SHA-256 is `ae754c81364946ad1424db2ee1900ccb1931190363a8fb77d4beae8832f1516a`; release binary SHA-256 is `007c8eca983fa8ffdf12e4e03570502712db0d43e7c39a4c5167debf621e2069`.

The read-only fixture `docs/ux-evidence/fresh-workbench-ux-critic-round55/fixture-all-anchors-v5.json` has SHA-256 `26ce57284b3b8d2aecd0e018a3f841936a48ec5fa6d16c12ca94e291f91743ba`. Tested at 1000×700 and 1256×756 with the full project path shown. No Save or Save As action was used.

## Result

**Pass.** At 1000×700, the expanded-path Design hierarchy viewport is 81 px high, up from the previously observed 38 px. At 1256×756 it is 90 px high. The four component roles can each be selected and brought fully into the viewport above the fixed lower fidelity banner using the hierarchy scroll controls. A fresh evdev UInput keyboard pass also moved selection through Battery → Outbound → Return → Load at both sizes.

| Window | Design viewport | Selected row bounds after scrolling | Banner gap |
| --- | --- | --- | --- |
| 1000×700 | `[15,391,146,81]` | Battery `[15,391,146,62]`; Outbound `[15,391,146,62]`; Return `[15,391,146,62]`; Load `[15,410,146,62]` | Viewport bottom 472; banner top 487 (15 px) |
| 1256×756 | `[19,434,208,90]` | Battery, Outbound, Return and Load each `[19,434,208,62]` after the corresponding scroll-button step and selection | Viewport bottom 524; banner top 543 (19 px) |

The full hierarchy and banner are shown in the per-role screenshots listed below. Focused rows report a 62 px accessible extent, including the focus outline; the ordinary row layout is 60 px (Battery is 62 px). During keyboard auto-scroll, the Outbound/Return focus extent begins 2 px above the viewport edge. The screenshot shows their text and row content fully painted, and the focus outline is away from the lower banner. The explicit scroll-control plus selection cases place each selected row extent wholly within the viewport.

## Path access and project invariance

The expanded path entry is focusable and exposes the complete 101-character path through its AT-SPI Text interface at both sizes. The AT-SPI Value interface is absent. Home and End moved the input’s visible text to its prefix and suffix; see `path-home-1000.png` and `path-end-1000.png`. Hiding and showing the field restored the visible path at 1000×700, and the post-toggle 1256×756 AT-SPI probe still returned the exact fixture path. The fixture file hash is unchanged.

The project title remained `ElectroCAD - Disposable route endpoint separation review fixture`. Only hierarchy selection, hierarchy scroll position, and the view tab changed. No project edit was made or saved.

## Run results and camera

Ran the fixture once for one simulated hour to seed a stable native Results snapshot, then left it untouched during hierarchy navigation. The result remained complete at sample 3600/3600. Chart descriptors, sample time, and all eight cumulative ledger entries are byte-for-byte identical before and after hierarchy selection at both sizes. The final displayed values remained 1.991 A, 47.841 V, 90.05% SOC, 25.33 °C for both wires, and a `8.961194e-9 J` residual.

At each size, the 3D viewport crop before and after the selection traversal is pixel-identical: 0 changed pixels in a 602×346 crop at 1000×700 and 0 in a 712×398 crop at 1256×756. No camera input was sent. Comparisons and source data are recorded in `state-comparison.json`.

## Restoration

Closed the Workbench through Hyprland without saving. No Workbench or file-picker client remains. Workspace 4 is active with no window; the original Ghostty and Chrome clients retain their workspace and geometry. HDMI-A-1 remains 3840×2160 at scale 1 and 30 Hz. The cursor is restored to `(3839,1080)`. Toolkit accessibility, screen reader, and AT-SPI bus status match their original disabled values. All restoration checks pass in `restoration-check.json`.

## Evidence index

- `state-comparison.json`: source/binary/fixture hashes, row bounds, result/ledger invariants, path access, camera crop comparison, and restoration status.
- `keyboard-battery-1000.png`, `keyboard-outbound-1000.png`, `keyboard-return-1000.png`, `keyboard-load-1000.png`; corresponding `keyboard-*-1256.png`: native UInput navigation states.
- `battery-selected-1000.png`, `outbound-selected-1000.png`, `return-selected-1000.png`, `load-selected-1000.png`; corresponding `button-*-1256.png`: scroll-control alignment and selected row states.
- `path-home-1000.png`, `path-end-1000.png`, `path-hidden-1000.png`, `path-restored-1000.png`, `path-atspi-probe.json`, `path-atspi-probe-1256.json`: full path availability and hide/show check.
- `run-hour-1000.png`, `results-after-hierarchy-1000.png`, `results-after-hierarchy-1256.png`: retained run state before and after hierarchy interactions.
- `camera-viewport-before-1000.png`, `camera-viewport-after-1000.png`, `camera-viewport-before-1256.png`, `camera-viewport-after-1256.png`: pixel-identical viewport crops.
- `desktop-before.json`, `desktop-after.json`, `restoration-check.json`: desktop and accessibility restoration.
- `input-log.jsonl`, `keyboard-events.jsonl`: AT-SPI actions and evdev UInput navigation log.
