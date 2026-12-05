# Native retest input log

- Hyprland 0.57.2, HDMI-A-1 3840×2160, scale 1; workbench reported `xwayland=false`.
- Launched the rebuilt `target/workbench-ui/debug/electrocad-workbench-prototype`.
- Floated its native client with `hl.dsp.window.float({ action = "toggle" })`.
- Resized with `hl.dispatch(hl.dsp.window.resize({window="address:<client>",x=1000,y=700,relative=false}))`, then moved to (470,730) for the 1000×700 capture. Resized and moved to (100,100) for the 1256×756 capture.
- All UI pointer events were synthetic Hyprland Lua cursor moves plus `mouse:272` click events. No physical mouse or keyboard was used.
- Used the Design hierarchy scroll-down buttons to reveal and select Return wire. Scrolled Properties to Initial temperature, changed 25→35 °C, and applied it. This remained unsaved.
- Clicked Single Step. At t=1 s, Results showed the retained sample and dashboard rows `Outbound 25.00 °C` and `Return 34.95 °C`; captured at 1000×700 and 1256×756.
- Clicked Run 1 hour. The run completed at 3600 s with `FINAL WIRE TEMP`; both rows read 25.33 °C.
- Clicked Previous once. Results selected sample 3599/3600 at 3599 s, while the dashboard retained the same FINAL endpoint values.
- Selected Battery and changed capacity 20→1000 Ah; applied it without saving. Set Run Until target to 1e9 s; clicked Run Until then Pause. Captured paused LATEST state at t=1552 s.
- Clicked Resume, then Cancel. Captured canceled LATEST state at t=1872 s.
- Closed the app through Hyprland. Confirmed workspace 1 and the prior Ghostty window were active; no project save occurred.
