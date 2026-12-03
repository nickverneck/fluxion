# Orca completion debounce retest — 2026-12-03

## Environment and method

Reviewed the ElectroCAD workbench in native Hyprland 0.57.2 Wayland at scale 1 on a 3840×2160 display. The GPUI window was floating at 1000×700 (`xwayland=false`). The application launched with `./prototypes/workbench-ui/run.sh`; Orca 51.2 ran from the isolated staged runtime.

I focused **Run 1 hour** using AT-SPI `Component.GrabFocus` (`true`), then activated it with Hyprland keyboard-style `send_shortcut` sending Return to the app window. The dispatch returned `ok`. I did not call AT-SPI `Action.DoAction` to start the run. The simulation completed at 3,600 s and retained 3,600 reports.

No project or design parameters were saved or changed. No physical keyboard or human-rated listening was used. The host `toolkit-accessibility` setting was `true` before and after; it was not changed.

## Completion announcement — passed

The separate off-screen node appeared in the AT-SPI tree as a StatusBar with 1×1 px extents at `(11, 525)` while idle. Its static `GetAttributes` result was empty; the tree does not expose the live setting there. During completion, Orca received the terminal announcement after the one-second delay.

Orca logged exactly one `SPEECH OUTPUT: 'Simulation complete. Results are available.'` at 05:51:45.950346. The Orca focus manager reported **Run 1 hour** immediately before and after processing the announcement. This verifies keyboard-style activation and retained Run focus for the tested one-hour workflow.

Two unrelated `Ignoring object:announcement due to multiple instances in short time` messages occurred at 05:51:44.847892 and 05:51:44.851386 while the Results sample/tree was updating. The delayed completion event arrived about one second later and was spoken; it was not suppressed. The focused excerpt is in [completion-live-debounce-speech.txt](completion-live-debounce-speech.txt). The [1000×700 screenshot](completion-live-debounce-retest.png) shows the completed Results view and visible detailed run status.

## Field and tolerance spot check

The live AT-SPI Text interface returned `12` for Outbound wire conductor size, `25` for Outbound initial temperature, and `25` for shared ambient temperature. Orca spoke all three values. Both blank tolerance fields exposed Text with `CharacterCount = 0` and did not expose a Value interface. Orca said `Optional` for Absolute and Relative tolerance.

## Limits and cleanup

This confirms Orca's speech log and PipeWire-backed speech dispatch path, not a human-rated audio assessment. It does not validate physical keyboard input, X11, fractional scaling, or explicit run-start narration; the latter remains a separate UX follow-up. The chart-group navigation and long sample-announcement findings from the initial task review also remain open.

The app, Orca, Speech Dispatcher, and speech module were stopped. The staged runtime was removed, `/run/user/1000/speech-dispatcher` test files were cleaned, Ghostty returned to its original full-width tiled layout, and `toolkit-accessibility` remained `true`. No project file was written.
