# Native Wayland review input log

- Date: 2026-12-04.
- Hyprland 0.57.2, HDMI-A-1 3840×2160, scale 1.
- Workbench was native Wayland (`xwayland=false`), initially shown at 1000×700, then 1256×756.
- App launched with `./prototypes/workbench-ui/run.sh`.
- All pointer actions below were synthetic Hyprland Lua events via `hl.dsp.cursor.move` and `hl.dsp.send_shortcut({key="mouse:272"})`; no physical mouse or keyboard was used.
- Clicked Run 1 hour. The Results view showed sample 3600/3600 at 3600 s, three actual-sample charts, and final dashboard values.
- Selected Return wire, scrolled its Properties panel to Initial temperature, replaced 25 with 35 °C, and clicked Apply. The workbench showed “Return wire initial temperature updated · next run starts at t = 0 s” and “UNSAVED CHANGES.” No project was saved.
- Clicked Single Step. At t=1 s the dashboard displayed `LATEST WIRE TEMP 25.00 / 34.95 °C`, with no Outbound/Return labels in that tile. The current and voltage values were 1.992 A and 47.841 V; residual was −1.332268e−14 J and visibly marked NO LIMIT.
- Resized the same app to 1256×756. The asymmetric temperature summary still read `25.00 / 34.95 °C` without role labels.
- Results End navigation exposed the numerical residual and the blank-by-default energy tolerance controls. The screen explicitly stated `NO LIMIT` and “no pass/fail limit applied.”
- No project file was saved. No source file was edited by this review.
