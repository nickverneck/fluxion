# Offscreen Library role activation on native Wayland

Direct AT-SPI Click now opens Design and selects the requested component at 1000×700 and 1256×756. Focus lands on the selected Design hierarchy item. An unapplied route-coordinate draft still requires a decision before the role changes.

## Direct activation and focus

I set the demo load to 12 Ω in memory, ran to 3 s, and opened Library at its top scroll position. For each target I queried its AT-SPI bounds and called its advertised Click action once, leaving focus on the Library tab and the scroll position alone until activation. The bounds below are relative to the app window.

| Client size | Before Click | Settled result |
| --- | --- | --- |
| 1000×700 | Load selected. Return wire link started at y=707, below the Library pane's bottom at y=472. | Click returned true. Design opened. The hierarchy exposed Return wire as `Focused` and `Selected`, and Properties showed the Return wire editor. [Before](retest-before-return-click-1000.png) · [After](retest-after-return-click-1000.png) |
| 1256×756 | Return wire selected. Load link started at y=774, below the Library pane's bottom at y=524. | Click returned true. Design opened. The Load hierarchy item was `Focused` and `Selected` with its full cyan outline, and the resistance editor still showed 12 Ω. [Before](retest-before-load-click-1256.png) · [After](retest-after-load-click-1256.png) |

The Results view stayed selected across both actions. Run #1 retained sample 3 of 3 at t = 3 s and the displayed current, terminal voltage, and residual of 3.967 A, 47.683 V, and −7.928e−15 J. The project remained unsaved and the hierarchy continued to report the 12 Ω load.

At 1000×700 I repeated the Return wire transition with an AT-SPI focus request followed by generated Return. The final panel, selection, and focus matched the direct action. With the two-line unsaved-project notice shown, the hierarchy viewport was 54 px tall and the focused Return row was 62 px tall. Its label and the top and sides of the cyan outline were visible. The bottom 8 px were clipped after both input paths. [Direct action](retest-after-return-click-1000.png) · [Focus plus Return](retest-after-focus-return-1000.png)

## Route-coordinate draft

I opened the repository's [70-point Outbound fixture](../selected-point-context-wayland-2026-12-01/70-point-outbound-route.json), ran to 3 s, and entered `0.1` m in the Outbound P1 X editor without applying it. Direct Click on the offscreen Load link at 1256×756 and the offscreen Return wire link at 1000×700 showed the corresponding confirmation in Design while Outbound remained selected. AT-SPI focus landed on **Discard and continue**. Both actions were visible at both sizes. At 1000×700 the Properties scroll viewport clipped the start of the prompt, including the requested role. The full message, including **Return wire**, was present in the AT-SPI status node. [Compact prompt](retest-route-draft-confirmation-1000.png) · [Wide prompt](retest-route-draft-confirmation-1256.png)

Generated Tab then Return selected **Keep editing** at both sizes. The prompt closed, focus returned to the X editor, and the `0.1` m draft remained. The saved Outbound P1 coordinates stayed `(0, 0, 0)` m and Results retained sample 3 of 3 at t = 3 s. [Kept draft and X focus](retest-route-draft-kept-1256.png)

## Environment and cleanup

I built and launched the current prototype via `./prototypes/workbench-ui/run.sh`. Hyprland 0.57.2 reported `xwayland=false` on HDMI-A-1 at scale 1. The screenshots are app-client crops. This pass used AT-SPI actions, AT-SPI focus requests, and Hyprland-generated key events. Physical input, spoken screen-reader output, and other display scales were outside the pass.

I closed the test client without saving project changes. The desktop returned to the initially empty workspace 9, with both existing windows in their original positions on workspace 1 and the pointer at (540, 389). At both the start and finish, AT-SPI `IsEnabled` and toolkit accessibility were `true` and the screen-reader setting was `false`.
