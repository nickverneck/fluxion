# Dashboard wire-temperature labels — native Wayland retest

Date: 2026-12-04  
Compositor: Hyprland 0.57.2  
Display: HDMI-A-1, 3840×2160, scale 1  
Application: native Wayland (`xwayland=false`)  
Client sizes: 1000×700 and 1256×756

## Result

The rebuilt app shows the two temperature values in separate, role-labeled rows. The 1000×700 screenshot shows the asymmetric one-second snapshot as `Outbound 25.00 °C` and `Return 34.95 °C`; both rows fit within the `LATEST WIRE TEMP` tile, and the tile fits in the bottom metrics strip. The same values and layout are visible at 1256×756. No overlap or clipping was observed.

The run was started with Return’s initial temperature set to 35 °C while Outbound stayed at 25 °C. At one second, Return had cooled to 34.95 °C. Selecting Return did not alter the displayed role order.

After Run 1 hour completed at 3600 s, the dashboard showed `FINAL WIRE TEMP` with `Outbound 25.33 °C` and `Return 25.33 °C`. Clicking Previous changed the Results sample to 3599/3600 at 3599 s while the dashboard retained those FINAL endpoint values and labels.

For LATEST-state coverage, the battery capacity was changed in memory to 1000 Ah, Run Until was set to 1e9 s, and Pause was activated. At 1552 s the dashboard showed `LATEST WIRE TEMP` and both role labels. Resume followed by Cancel produced a canceled snapshot at 1872 s; `LATEST WIRE TEMP` and both role labels remained visible. The equal values in these later snapshots do not affect the role-label check.

## Captures

- [Initial compact layout](initial-1000x700.png)
- [Asymmetric single-step snapshot at 1000×700](single-step-asymmetric-1000x700.png)
- [Same snapshot at 1256×756](single-step-asymmetric-1256x756.png)
- [Completed one-hour result](one-hour-final-1256x756.png)
- [Previous Results sample with FINAL dashboard values](final-with-previous-sample-1256x756.png)
- [Paused LATEST snapshot](paused-latest-1256x756.png)
- [Canceled LATEST snapshot](canceled-latest-1256x756.png)

## Input and restoration notes

Window sizing and pointer input used Hyprland Lua dispatch, not a physical mouse. The initial tiled client was floated, resized exactly to 1000×700, then to 1256×756, and positioned at screen coordinates (100,100) for the latter captures. The application ran on native Wayland throughout.

Return’s initial temperature was changed from 25 °C to 35 °C. Battery capacity was later changed from 20 Ah to 1000 Ah to make a paused long-target run practical. These were unsaved in-memory edits. The app was closed through Hyprland, discarding them; workspace 1 and the previously active Ghostty window were restored. No project was saved.

All pointer actions were synthetic. The native pass did not use a physical mouse, physical keyboard, Orca, or other screen reader. The accessible name and both temperature orderings are covered by the implementation’s TestPlatform regressions; this native pass visually exercised the Outbound-25 °C / Return-35 °C initial ordering. High-DPI and other display scales were not tested.
