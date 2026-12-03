# Clean Orca run-start announcement repeat

Date: 2026-12-03

## Method

Orca 51.2 started before the current workbench build on native Hyprland Wayland. The app was floated at 1000×700, Orca's debug log was captured from before launch, and AT-SPI `Component.GrabFocus` focused `Run 1 hour`. One compositor-sent Return activated that button exactly once. I waited four seconds after activation, then inspected the accessibility tree. No second action or project edit/save occurred.

Speech Dispatcher could not connect and the PipeWire HDMI sink was suspended. `SPEECH OUTPUT` below records Orca's generated speech request; it does not establish audible playback or human intelligibility. The keyboard event was synthetic, not physical.

## Result

The complete log contained exactly one `SPEECH OUTPUT` line for `Simulation started.` and exactly one for `Simulation complete. Results are available.` The start was at 08:39:04.083434 and completion at 08:39:05.489512, 1.406078 seconds later. Both appeared in the expected order. The measured gap is consistent with the existing one-second terminal-announcement delay; the simulation worker's exact wall-clock duration was not instrumented.

The simulation status panel reported `Complete · reached t = 3600.000 s`. Orca's focus manager reported `Run 1 hour` around both events. It temporarily identified the still-focused button as unavailable while the worker was active, then identified the same button as enabled after completion.

After completion, AT-SPI exposed two distinct sibling `status bar` nodes: `Simulation started.` at window path `0.34` and `Simulation complete. Results are available.` at `0.35`. Both reported `ENABLED`, `SENSITIVE`, `SHOWING`, and `VISIBLE`; neither was focusable. The Run button remained focused.

This clean single-run capture does not reproduce the unpaired later start from the earlier multi-action session. It cannot establish whether that earlier excerpt ended before its completion event; repeated-run behavior remains open. Resume and Run Until were not tested.

## Cleanup

The workbench and Orca were stopped, the staged runtime at `/tmp/fluxion-orca-repeat.u0RbJt` was removed, AT-SPI was restored to its initial disabled state, and `toolkit-accessibility` remained `true`. Ghostty returned to the full 3796×2116 logical workspace. No project was saved.
