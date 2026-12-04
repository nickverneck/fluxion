# Results disclosure native Wayland retest — 2026-12-03

## Setup

Tested the rebuilt workbench on Hyprland 0.57.2 using native Wayland (`xwayland=false`, scale 1). Each size began with a new workbench instance and a collapsed Results view. The built-in design was changed in memory to a 12 Ω load and run to 3 s; the completed results contained three reports. No project or design was saved.

At 1000×700, both controls were tested in the first fresh instance. At 1256×756, a fresh instance was used for the full successful retest recorded under `wide-retest2/`. A preceding wide instance passed the sample-control check but exited with status 143 before its chart check; it was relaunched, and both controls passed in the successful fresh wide instance.

## Interaction method

AT-SPI `Action.Click` opened each collapsed disclosure. For keyboard validation, Hyprland 0.57.2 generated Return and Space shortcuts to the native Wayland window using `hl.dsp.send_shortcut`. Every key transition was followed by a fresh AT-SPI tree query and screenshot. The window remained native Wayland throughout.

## 1000×700

- **Exact sample values:** AT-SPI click changed the name to `Hide exact sample values`, focused the same control, and reported `EXPANDED`, `VISIBLE`, and `SHOWING`. Its bounds after reveal were `[185,209,584,29]`. The complete paragraph exposed current `3.9665311265546572 A`, battery terminal voltage `47.682677509875624 V`, load voltage `47.59837351865589 V`, and both end-of-step wire temperatures `25.02195143353003 °C`.
- **Wire temp chart:** AT-SPI click changed the name to `Hide exact data details for Wire temp chart`, focused the control, and reported `EXPANDED`, `VISIBLE`, and `SHOWING`. Its bounds were `[592,372,177,31]`. The complete paragraph exposed the data and axis ranges, series, padding rules, and post-step temperature semantics.
- **Keyboard:** For each control, Return closed and reopened the disclosure, and Space closed and reopened it. Each transition updated the accessible name and `COLLAPSED`/`EXPANDED` state, retained focus on the toggle, and kept the toggle `VISIBLE`/`SHOWING` at the same position; its height varied from 29 to 31 px with layout changes. The paragraph appeared only while expanded.
- **Evidence:** `1000-sample-key-activation.log`, `1000-chart-key-activation.log`, and the matching `1000-*.png` screenshots. The AT-SPI click details and full paragraphs are in `1000-sample-atspi-open.log` and `1000-chart-atspi-open.log`.

## 1256×756

- **Wire temp chart:** In the fresh wide Results view, the collapsed control initially had bounds `[733,403,214,29]`. AT-SPI click opened and focused it; the expanded toggle stayed at `[733,372,214,29]`, with `EXPANDED`, `VISIBLE`, and `SHOWING`. The complete chart paragraph was available in the accessibility tree and visible in the screenshot.
- **Exact sample values:** Its collapsed control initially reported `[253,574,694,29]`. AT-SPI click revealed and focused it at `[253,209,694,31]`; it reported `EXPANDED`, `VISIBLE`, and `SHOWING`. The full exact-sample paragraph was exposed.
- **Keyboard:** For both controls, Return and Space each closed and reopened the disclosure. Every transition retained focus and VISIBLE/SHOWING state on the toggle at the same position; its height varied from 29 to 31 px with layout changes. The accessible name and expanded state changed correctly, and paragraph content appeared only while expanded.
- **Evidence:** `wide-retest2/chart-key-activation.log`, `wide-retest2/sample-key-activation.log`, and the matching screenshots. The 12 Ω setup and completed three-report result are recorded in `wide-retest2/setup.log`.

## Harness notes

The AT-SPI bridge logged non-fatal unknown-signature warnings during accessible-tree updates. One initial run-status poll also encountered a stale accessibility node while the result tree was being replaced; a fresh AT-SPI query confirmed completion at 3 s, and all later interaction and state checks succeeded.

## Cleanup

Closed the workbench without saving. The original workspace 2 layout and active Google Chrome Help window were restored: both Chrome clients returned to their original 1891×2116 tiled bounds, the pointer returned to `(409,1307)`, and screen-reader remained false while toolkit accessibility remained true, matching the pre-test snapshot. No accessibility setting was changed. Before/after desktop snapshots are included in this directory.
