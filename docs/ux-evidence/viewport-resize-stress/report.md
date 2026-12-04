# Native Wayland viewport resize stress

**Date:** 2026-12-04

**Scope:** Direct-wgpu viewport resizing with a saved routed project, selected route point, and retained results.

## Setup

- Hyprland 0.57.2, native Wayland (`xwayland=false`), RTX 3080, HDMI-A-1 at 3840×2160 and scale 1.
- A dedicated debug Workbench (PID 318922, workspace 4) opened a temporary copy of the tracked 70-point outbound-route V3 fixture. The protected Workbench (PID 259162) stayed on workspace 3 at (100,100), 1256×756.
- Outbound P1/70 was selected and inspected. Run #1 completed at the battery SOC cutoff, `t = 14508.509434059852 s`, with 14,509 reports. The visible values were 4.714 A, 47.623 V, 5.00% SOC, 26.84 °C on each wire, and an 8.076e−8 J residual.
- The attempted short baseline was mistargeted: the synthetic keyboard lacked `KEY_A`, so Ctrl+A did not clear the default 3600 s target; `3` appended to it, and Run Until targeted 36003 s. The battery cutoff produced the completed result used for state-preservation checks. No project design input was changed or saved.

## Resize sequence and redraw observations

The logged matrix was **1000×700 → 1120×700 → 1256×756 → 1000×1100 → 1000×700 → 1256×756 → 1000×700**. The 1120×620 request was clamped to 1120×700 by the Workbench's declared 700 px minimum height. The original 1000×700 and 1256×756 endpoints were repeated.

For each of the six logged transitions, the early screenshot began about **55.7–57.0 ms** after resize and window-origin normalization. `grim` calls took **104–146 ms**. A settled screenshot began **357.6–359.4 ms** after the preceding early capture finished. These are screenshot sampling gaps, not frame or presentation timings.

The early captures show parts of the Workbench content shifted or clipped while the window is being resized. At 1256×756, the dedicated pre-Fit capture [07](07-before-fit-1256x756.png) was correctly cropped at the client's reported (100,100), 1256×756 bounds, but was sampled about 100 ms after resize and origin normalization while the visible content still had its previous layout. That delay is an estimate from the live capture sequence; exact timestamps for captures 07/08 were not recorded. The later [Fit capture](08-fit-1256x756.png), sampled roughly 0.6 s after resize by the same sequence estimate, shows the complete route and full Workbench layout. The six early/settled pairs in the [capture log](resize-capture-log.json) show no persistent blank viewport or error banner. This review does not attribute the transient to a specific GPU or compositor cause.

The fitted 70-point route remained in frame at both required endpoints: [1256×756](12-fit-after-pick-1256x756.png) and the final [1000×700](14-fit-final-1000x700.png). The portrait 1000×1100 intermediate and repeated endpoint frames are linked from the [capture log](resize-capture-log.json).

## Picking, Fit/Reset, and preserved state

At 1256×756, a Hyprland-targeted synthetic click on the outbound centerline changed the selected component from Load back to Outbound, exposing `Saved · Outbound · P1/70`. See the [Load selection before the pick](10-load-before-route-pick.png) and [Outbound selection after it](11-route-pick-outbound.png). Clicking the visible Next point control once also changed P1 to P2; the final centerline pick returned selection to P1.

After the route pick, Fit and Reset were each activated. The selected Outbound P1/70 state, 5 m camera reference scale, saved project state, and stopped Run #1 cutoff result remained the same across the [Fit frame](12-fit-after-pick-1256x756.png), [Reset frame](13-reset-after-pick-1256x756.png), and final [1000×700 Fit frame](14-fit-final-1000x700.png). The [AT-SPI state comparison](interaction-state.json) records the client identity, selected route context, camera scale, and visible result status before and after the camera actions; it does not record a stable project identifier.

## Limits

- Point navigation and route-coordinate controls were clipped below the visible Properties area at 1000×700, so P1 was used as the selected point; a P35 jump was not completed. The point controls were visible at 1256×756.
- Input was synthetic through Hyprland's cursor and target-window shortcut dispatch. This was not a physical mouse/trackpad test. No scale-above-1/high-DPI or actual GPU device-loss test was performed.
- The short three-second result was not obtained because of the target-entry mistake above. The retained cutoff result is used only to check that resizing and camera actions preserve completed results.
- Screenshot capture gaps are not FPS, draw-entry intervals, compositor presentation cadence, or GPU timing. The broader GPUI release review remains open under P1 #4.

## Evidence

- [Resize dimensions, origins, and capture timing](resize-capture-log.json)
- [Pre/post Fit and Reset accessibility state](interaction-state.json)
- [Initial 1000×700 view](00-before-1000x700.png)
- [Minimum-height response](00-min-height-clamp-1120x700.png)
- [Transition and settled screenshots](resize-capture-log.json)
- [Fit, route-pick, Reset, and final endpoint screenshots](12-fit-after-pick-1256x756.png), [10-load-before-route-pick.png](10-load-before-route-pick.png), [11-route-pick-outbound.png](11-route-pick-outbound.png), [13-reset-after-pick-1256x756.png](13-reset-after-pick-1256x756.png), [14-fit-final-1000x700.png](14-fit-final-1000x700.png)

The files named `01-wide-short-*` are exploratory 1120×620 screenshot crops from the rejected shorter-height request, not full accepted-client captures. The client-reported minimum was 1120×700; the logged matrix and settled 1120×700 capture use the actual client bounds. The detailed [route-pick state](route-pick-state.json) records the target-window input and selected-role transition.
