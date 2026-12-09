# Fresh routed-project Workbench UX review

## Result

At 1000×700, the measured XYZ-to-route result and its visible centerline caveat are readable, but the relocated `Inspect` and `Point controls` actions are difficult to reach reliably. The Properties arrows move in 64 px increments: after one Down, the actions are at y=461–490 and the scroll body ends near y=480; after two Downs they are at y=397–426 and the pinned result card/scroll-body boundary starts near y=414. Those positions clip the buttons on opposite sides and the arrows skip the 29 px interval where the whole row fits. A synthetic high-resolution wheel delta of +30 reaches y=417–446, proving the row is reachable by fine scrolling. Keyboard Tab/Shift+Tab and AT-SPI `GrabFocus` did not reveal the clipped controls. At 1256×756, the pinned result, summary, and actions all fit without scrolling.

This is one compact-layout reachability finding, tracked as P2 #68 in [the backlog](../../backlog.md). The review did not find a separate issue in result meaning or caveat visibility.

## Walkthrough

- Opened the disposable V5 fixture and selected Outbound P1/3. The mode control clearly identified `XYZ → route`; entered query `(0.4, 0.3, 2.5) m` and measured. The card reported the nearest saved centerline point `(0.4, 0, 2) m`, `0.58309518948452999 m`, segment 1, fraction 0.4, station 2.4 m. The visible copy says this ideal centerline result does not provide conductor-surface clearance, contact, or connectivity.
- At 1000×700, the result card remains pinned while Properties scrolls. The saved route summary and actions start below the initial viewport. Two fixed-arrow steps skipped the fully visible action position. Fine wheel input made both controls fully visible; pointer activation of `Inspect` showed the local route view, and activation of `Point controls` showed/focused the point-number editor. Switching back to `Same route` cleared the measurement and restored the saved P1 context and actions in the pinned area.
- Compact Results view showed the selected sample (`Sample 1 of 1 · t = 1 s`) and current, terminal/load-voltage, and wire-temperature plots alongside the still-pinned measurement. Wide Results view showed the measurement, summary, and both actions fully visible. The one-step result existed only in the disposable process; nothing was saved.
- The labels, output units, selected route context, measurement fields, and caveat were understandable. The concrete issue is the mismatch between the scroll buttons' coarse step and the small compact visibility window, compounded by keyboard focus that stays clipped.

## Evidence

All screenshots and captured AT-SPI trees are in this directory. Key pairs:

| Capture | What it records |
|---|---|
| `measurement-result-1000x700.png`, `measurement-result-atspi.json` | Compact result value and visible caveat |
| `properties-scroll-pointer-1-1000x700.png`, `properties-scroll-pointer-1-atspi.json` | First 64 px Down: action bounds y=461–490 |
| `properties-scroll-pointer-2-1000x700.png`, `properties-scroll-pointer-2-atspi.json`, `properties-scroll-pointer-2-right-3x.png` | Second Down: action bounds y=397–426, clipped at the scroll-body top |
| `fine-wheel-up-30-1000x700.png`, `fine-wheel-up-30-atspi.json` | High-resolution wheel position: both actions y=417–446; Point controls focused |
| `inspect-focus-1000x700.png`, `inspect-focus-atspi.json`, `tab-to-point-controls-1000x700.png`, `tab-to-point-controls-atspi.json` | Focus does not scroll either action into view |
| `inspect-action-1000.png`, `point-controls-action-1000.png`, matching `*-atspi.json` | Both actions activated successfully at the fine-wheel offset |
| `same-route-1000.png`, `same-route-1000-atspi.json` | Context repinned after returning to Same route |
| `result-wide-top-1256.png`, `result-wide-top-atspi.json`, `result-1256-results.png` | Wide result/actions and Results sample |
| `result-1000-results-top.png`, `result-1000-results-top-atspi.json` | Compact Results plots and pinned result |

## Provenance and method

- Review date: 2026-12-09. Native Hyprland Wayland, `xwayland=false`, monitor HDMI-A-1, scale 1. Workbench client sizes were 1000×700 and 1256×756 logical pixels.
- HEAD: `0a248c2c38e25d06c462a6127a1e06f77c0f03a6`. This review makes no product-source changes.
- Launched artifact: `target/workbench-ui/release/electrocad-workbench-prototype`, SHA-256 `966a4eb8a7de91be1cc4dcf53a5bcea6c2ccb5524eaa0d6f0ee07000ef8c2101`.
- Source snapshot hashes: `prototypes/workbench-ui/src/main.rs` `d064fb06bba169642ad4aa4d0a3265a67b62e9fb58d7eb75111036debdb5db30`; `crates/geometry/src/lib.rs` `3a2224e74d14cd24cec76bba48d22cbf6a4fd3609a4d9857a37ce24327c28c1e`.
- Fixture: `docs/ux-evidence/fresh-workbench-ux-critic-round55/fixture-all-anchors-v5.json`, SHA-256 `26ce57284b3b8d2aecd0e018a3f841936a48ec5fa6d16c12ca94e291f91743ba`; opened into a disposable app session, not saved. The original Ghostty workspace 1 and Chrome workspace 2 windows were left untouched. The one-step Results sample was generated only inside this disposable session.
- Screenshots are native compositor captures. UI actions and resizing were driven with Hyprland compositor injection; the fine wheel delta used a transient `python-evdev` UInput device. AT-SPI snapshots used `capture_tree.py`. Physical mouse/keyboard and screen-reader speech were not tested. AT-SPI bus enablement and toolkit-accessibility were temporarily enabled for capture and restored to disabled; screen-reader enablement remained disabled.
- No Save/Save As action was used. The project file on disk was unchanged. This report and evidence, plus one unchecked backlog task, are the only repository changes; no commit was made.
