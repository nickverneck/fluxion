# Orca completion-live retest — 2026-12-03

## Environment and method

Reviewed the workbench in native Hyprland Wayland at scale 1 on a 3840×2160 display. The GPUI window was floating at 1000×700. The application built and launched with `./prototypes/workbench-ui/run.sh`; Orca 51.2 was run from the staged, isolated user-local runtime. The simulation completed normally and retained 3,600 reports through 3,600 s.

I focused **Run 1 hour** with AT-SPI `Component.GrabFocus` and activated the control through its AT-SPI `Action.DoAction` action. Orca spoke the button name and its description before activation. This was synthetic AT-SPI interaction, not physical keyboard input. The focus manager reported the window frame at the completion event, so this pass does **not** establish that keyboard focus stayed on Run; the next retest must use keyboard-style activation and verify the focus locus.

No project was saved and no design parameters were changed. The host `toolkit-accessibility` setting was `true` before and after; it was not changed. No human-rated listening was performed.

## Completion announcement — failed

The visible run status reached `Complete · reached t = 3600.000 s`. The new separate live node existed in the AT-SPI tree while idle as an empty StatusBar-role node (`GetRole` = 54) with 1×1 px extents at `(11, 525)`. Its static `GetAttributes` result was empty; the tree inspection alone does not report the polite setting.

At 05:39:00.6726, Orca received `object:announcement` for `Simulation complete. Results are available.` It immediately logged `Ignoring object:announcement due to multiple instances in short time`. There is no matching `SPEECH OUTPUT` line. The terminal event therefore still was not spoken.

The changing progress text is no longer a live region, but the Results snapshot creates and updates multiple accessible objects at completion. Orca also handles a `Sample 3600 of 3600 · t = 3600 s` announcement and Results child updates in the same short interval. The new terminal announcement collides with those tree events and remains suppressed. A sample-heading utterance is present; it is not completion speech.

The [selected speech-log excerpt](completion-live-retest-speech.txt) preserves the announcement, suppression, absent-speech marker, and focus-locus evidence. The [1000×700 completion screenshot](completion-live-retest.png) shows the visible terminal status and Results page.

## Additional UX follow-up

The explicit run-start announcement remains open. The activated button speech confirms the control action but does not say that simulation started. For the next completion retest, focus and activate Run with a synthetic keyboard shortcut, then verify both the spoken terminal message and the focus locus. Investigate delaying or otherwise scheduling the terminal announcement so it follows Results-tree updates and survives Orca's event batching.

## Limits and cleanup

This was a screen-reader speech-log check, not a human intelligibility study. It did not recheck conductor-field values or Optional tolerance wording; the separate post-fix Orca pass recorded those as passing in [the prior follow-up](completion-follow-up.md). The app, Orca, and Speech Dispatcher were stopped, and the desktop returned to its original Ghostty full-width layout. The staged Orca runtime was intentionally retained for the immediate follow-up retest requested by the coordinator.
