# Live Orca run-start announcement retest

Date: 2026-12-03

## Environment and method

- ElectroCAD workbench prototype running natively on Hyprland Wayland at a 1000×700 logical window size.
- Staged Orca 51.2 and AT-SPI2 2.62.2 were used. Activation used compositor-sent Return after moving AT-SPI focus; no physical keyboard input was used.
- The session did not save a project or edit design inputs. It used the existing demonstration model.
- Orca debug output records speech requests, but the staged Orca could not connect to Speech Dispatcher and the PipeWire sink was suspended. This report makes no claim that audible speech reached a listener.

## Results

### One-hour Run

The selected `Run 1 hour` activation produced a 3,600-report result spanning 1–3,600 s. For the targeted activation, Orca's debug speech log contained exactly one `Simulation started.` at 08:18:42.731086 and exactly one `Simulation complete. Results are available.` at 08:18:44.097042. The utterances were 1.366 seconds apart. The completion message therefore remained distinct and followed the start; the observed delay is consistent with the UI's one-second completion settle delay. The worker's precise wall-clock execution interval was not separately instrumented, so this does not independently prove a sub-second solver runtime.

Orca's focus manager reported `Run 1 hour` immediately before the start utterance and around the completion utterance. It continued to report the same button after completion, so the targeted run did not move focus.

AT-SPI exposed separate `status bar` children for start and terminal status. In the captured tree these were at window child paths `0.34` (`Simulation started.`) and `0.35` (`Simulation complete. Results are available.`); both were `ENABLED`, `SENSITIVE`, `SHOWING`, and `VISIBLE`, and neither was focusable. AT-SPI returned an empty `accessibleId` and `get_id() == -1` for both nodes; those paths distinguish the exported nodes, but the framework's internal node IDs were not exposed through these standard AT-SPI properties.

There were other Run attempts during the session. A later attempt at 08:21:22.082506 produced a `Simulation started.` debug utterance with no matching completion utterance in the captured excerpt. The final AT-SPI inspection showed child `0.34` still named `Simulation started.` and child `0.35` with an empty name. Because this final attempt's completion could not be established, the overall announcement behavior needs a clean repeat before this backlog item can close.

### Single Step

With `Single Step` focused, compositor-sent Return produced `Single simulation step started.` at 08:20:00.137568 and the existing `Single simulation step complete.` at 08:20:01.180146. This check passed for the observed action.

### Resume and Run Until

Resume was not verified. The default one-hour run completed before Pause could be focused and activated, so there was no safe Resume state to test. No temporary capacity change or project copy was used. Run Until was not tested.

## Cleanup and limits

The app and Orca were stopped, the staged runtime directory was removed, and the session AT-SPI bus flag was restored to its initial `false`; `toolkit-accessibility` remained `true`. Ghostty was the only remaining client and occupied the full 3796×2116 logical workspace. No project was saved. The debug log does not establish audible output or human-rated intelligibility.
