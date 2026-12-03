# Live workbench walkthrough on Wayland

At both 1000×700 and 1256×756, an offscreen component link in the Library reported a successful AT-SPI Click while leaving the old component selected. A focus request followed by Return reached the requested component each time.

## P1 · Direct accessibility activation of an offscreen Library role

1. Open the Library at its top scroll position. At 1000×700, start with Load selected. At 1256×756, start with Return wire selected.
2. Obtain the AT-SPI button named **Show Return wire in design view** at the smaller size or **Show Load in design view** at the larger size. Call its advertised `click` action without first moving focus or scrolling.
3. After at least 800 ms, inspect the rendered sidebar, its AT-SPI panel and the Properties selection. The call returns true, but the Library stays open and the original inspector stays selected. At 1256×756 the Load link's window coordinates were (28, 774), 190×48. Its Library scroll pane began at (19, 323) and measured 208×201. A compact Load activation from Battery also left the Library open.
4. Send an AT-SPI focus request to the same button, then send Return. Design opens with the requested role selected and the corresponding wire or load editor.

Users who activate a button directly from their assistive technology receive a success response for a navigation action that never happens. Bind the AccessKit Click to the same role-selection and Design-tab operation as keyboard activation, preserving route-draft decisions. Test an offscreen link without prior focus at both sizes and check that the panel changes once, that the inspector identifies the requested role and that browsing preserves design and results.

[1000×700 after direct action](07-after-return-action-1000.png) · [1000×700 after focus and Return](08-after-focused-return-1000.png) · [1256×756 after direct action](10-after-load-action-1256.png)

## Engineering workflow

| Interaction | Observed result |
| --- | --- |
| Startup and 3D preview | The demo opened with Battery selected. Choosing Load via the Library and opening the camera controls exposed six signed views. Selecting +X produced a side view. Reset and Fit returned to an oblique view. [Side view](02-load-camera-1000.png) |
| Unsaved inspector edit | Applying 12 Ω to the 24 Ω load changed the hierarchy to **Load: 12.00 Ω resistive**, set **UNSAVED CHANGES**, and showed the next-run restart at t = 0 s. |
| Run and inspect at 1000×700 | Run Until 3 s produced three reports. Two Return activations on Previous reached sample 1 at t = 1 s. The exact readings included 3.966531519468994 A and 47.598378233627926 V at the load. Opening the Current chart detail displayed the report count, time interval, plotted range and units. [Current chart detail](05-current-1000.png) |
| Continue at 1256×756 | Run Until 5 s retained five reports from 1–5 s. Terminal/load chart details named both voltage series. Previous and Next returned to sample 5. Its exact values included 3.9665307380662678 A and 47.59836885679521 V across the load. The final residual was −5.947e−14 J. The Viewport action returned to the design preview, where Fit was available. [Final sample](13-sample-1256.png) |

## Test environment

Ran the current build using the prototype's run.sh on Hyprland 0.57.2, HDMI-A-1 at 3840×2160, scale 1 and 30 Hz. Hyprland reported `xwayland=false`. The client was isolated on a temporary workspace. Screenshot coordinates cover only the app client. Interaction used AT-SPI actions, AT-SPI focus requests and Hyprland-generated keyboard events. Physical pointer picking, physical keyboard input, audible speech and higher display scales were outside this run.

The temporary workbench was closed without saving the project. Workspace 1, both pre-existing tiled windows, original active window and pointer position were restored. AT-SPI IsEnabled was verified false, toolkit accessibility true and screen-reader-enabled false.
