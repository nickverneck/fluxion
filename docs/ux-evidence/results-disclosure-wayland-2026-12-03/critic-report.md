# Results disclosure native Wayland check — 2026-12-03

## Setup

Fresh `./prototypes/workbench-ui/run.sh` launch on Hyprland 0.57.2, native Wayland (`xwayland=false`), scale 1. The workbench ran at 1000×700 and 1256×756. The built-in model was configured in memory to a 12 Ω load and run to 3 s; the retained results were completed and short. No project was saved. The load edit and run are recorded in `load-edit.log` and `short-run-1000.log`.

## 1000×700

- **Wire temperature chart:** AT-SPI `Action.Click` on `Show exact data details for Wire temp chart` succeeded. The control became focused and its name changed to `Hide exact data details for Wire temp chart`; AT-SPI reported `EXPANDABLE, EXPANDED, FOCUSED, VISIBLE, SHOWING`. The paragraph exposed the full range `25.006628987945888–25.022681073795944 °C`, all series/time bounds, axis rules, and post-step temperature semantics. The focused control outline is fully visible in `1000-chart-after-atspi-click.png`; the state and full paragraph are in `chart-click-1000.log`.
- **Exact sample values:** AT-SPI `Action.Click` on `Show exact sample values` succeeded and explicitly focused it. The button became `Hide exact sample values` with `EXPANDED, FOCUSED, VISIBLE, SHOWING`. The paragraph exposed full precision for current, terminal/load voltage, and both end-of-step wire temperatures; `1000-sample-focused-expanded.png` shows the fully visible focus outline and exact paragraph. Text and state are in `focused-controls-1000.log` and `sample-atspi-and-key-1000.log`.
- **Keyboard activation did not toggle either disclosure.** With the focused chart control, Hyprland Lua `send_shortcut` returned `ok` for `key="Return"` and `key="Space"`; the name remained `Hide exact data details for Wire temp chart` and state remained `EXPANDED`. I also tried `key="Enter"`, `key="enter"`, and `key="space"` on the chart with the same result. With the focused sample control, `key="Return"` and `key="Space"` returned `ok`, but its name remained `Hide exact sample values` and state remained `EXPANDED`. Example invocation:

  ```text
  hl.dispatch(hl.dsp.send_shortcut({window="address:0x55a37f549440",mods="",key="Return"}))
  ```

  This is the same Hyprland 0.57 `send_shortcut` helper used in earlier native critics. The buttons were AT-SPI `FOCUSED` before the key events. See `chart-keyvariants-1000.log`, `sample-return-space-1000.log`, and `sample-atspi-and-key-1000-warnings.txt`.

## 1256×756

- The Wire temp control's AT-SPI screen rectangle was `[733,372,214,31]`, focused/visible/expanded; its screenshot shows its ring fully in view (`1256-wire-chart-focused-expanded.png`).
- The sample control reported `[253,683,694,31]`, focused/visible/expanded, within the window's outer bounds. Its focus ring and control were absent from `1256-sample-focused-expanded.png`; the AT-SPI rectangle lies below the visible Results content area. This indicates the sample's reported visible state/focus does not ensure a visible control at this size and scroll position.
- Exact bounds and states are in `focused-controls-1256.log`. This pass prioritized the wide focused-bounds check after the 1000×700 key failures; no separate wide keyboard activation was performed.

## Cleanup and evidence

The app was closed. Hyprland returned to workspace 2 with the original four clients, tiling bounds, and active Chrome Help window; the pointer returned to `(409,1307)`. Toolkit accessibility remained `true` and screen-reader preference remained `false`. `clients-after.json`, `workspaces-after.json`, `workspace-after.json`, `pointer-after.txt`, and `*-after.txt` record cleanup; client geometry now matches the pre-test snapshot.

The directory contains before/after desktop snapshots, interaction logs, and screenshots. No source or backlog files were changed.
