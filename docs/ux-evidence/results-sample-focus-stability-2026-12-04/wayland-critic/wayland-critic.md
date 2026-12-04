# P2 #26 Wayland focus-geometry critic

## Result

**Pass.** Keyboard focus on Previous or Next does not change the pinned Results row, either navigation control's bounds, or the Current chart's bounds. The live focus border and fill are visible and not clipped. Tab skips the unavailable boundary control at both ends.

## Run and method

Built with `cargo build --manifest-path prototypes/workbench-ui/Cargo.toml` and launched a separate native Wayland instance, PID 300794, on workspace 4. Set the Load to 12 Ω and ran until 3 s. The run completed with three retained reports at 1, 2, and 3 s. Results stayed at the top scroll position for each capture. No source edits were made for this live critic.

At 1000×700 and 1256×756, I captured the AT-SPI tree and a window screenshot in the unfocused state, then sent real Tab key events through Hyprland: one Tab focused Previous at sample 2; a second focused Next. At sample 1, one Tab focused Next while Previous was unavailable. At sample 3, one Tab focused Previous while Next was unavailable. I queried only the critic process's AT-SPI tree.

## AT-SPI extents

The values below are `Component.GetExtents(SCREEN)` as returned by AT-SPI. Every bound was identical before and after focus changes, at each sample boundary, and across both focus stops at sample 2.

| Window | Pinned sample row | Previous | Next | Current chart |
| --- | --- | --- | --- | --- |
| 1000×700 | `(176, 121; 602×39)` | `(652, 126; 68×29)` | `(724, 126; 45×29)` | `(176, 195; 195×289)` |
| 1256×756 | `(244, 121; 712×39)` | `(830, 126; 68×29)` | `(902, 126; 45×29)` | `(244, 195; 232×289)` |

In pixel comparisons at sample 2, the Current chart crop and final summary cards were identical before and after focus at both sizes. Within the pinned row, pixel differences were confined to the button that received focus; the sample label and row position stayed fixed.

## Keyboard and visual findings

- At sample 2, both controls were enabled. Tab focused Previous; the next Tab focused Next.
- At sample 1, Previous was unavailable and Tab focused Next. At sample 3, Next was unavailable and Tab focused Previous. Neither unavailable control received keyboard focus.
- The focus fill is visible in the compositor screenshot. Sampled button fill pixels changed from the normal `#1b2330` to the focus fill `#1b2f40`; the accent border is visible at the existing 1 px width. It is distinct from the normal button and remains inside the button bounds.
- Representative screenshots: [sample 2, Previous focused, 1000×700](sample2-previous-focused-1000.png), [sample 2, Next focused, 1256×756](sample2-next-focused-1256.png), [sample 1 boundary, Next focused, 1256×756](sample1-next-focused-1256.png), and [sample 3 boundary, Previous focused, 1000×700](sample3-previous-focused-1000.png).

## Data stability

The sample 2 row remained `Sample 2 of 3 · t = 2 s` through both Tab transitions. All six final energy-ledger entries matched exactly across the unfocused, Previous-focused, and Next-focused AT-SPI snapshots at both window sizes:

- Battery chemical decrease: 571.1805104869966 J
- Battery internal-resistance heat: 3.776008976391048 J
- Load energy: 566.4013464586573 J
- Wire stored heat · aggregate: 0.9946381544191406 J
- Net wire-to-ambient convection · aggregate: 0.008516897529150792 J
- Numerical residual: −7.927686285214008×10⁻¹⁵ J

The final summary cards also remained pixel-identical: 3.967 A, 47.683 V, 99.98% state of charge, 25.02/25.02 °C wire temperatures, and −7.928e−15 J residual.

## Evidence and cleanup

The directory contains PNG screenshots and JSON AT-SPI trees for unfocused, Previous-focused, and Next-focused states at both sizes, including first/last boundary states. `capture_window.sh` and `capture_tree.py` reproduce the capture process.

AT-SPI was temporarily enabled for tree capture, then disabled. Toolkit accessibility was restored to `true`; the screen-reader setting remained `false`. Workspace 2 is active again. Critic PID 300794 is stopped. Original user PID 259162 remains alive on workspace 3 at `(100,100)`, size 1256×756. The cleanup verification is recorded in [cleanup-state.json](cleanup-state.json).
