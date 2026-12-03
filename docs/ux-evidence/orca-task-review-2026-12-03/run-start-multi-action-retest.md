# Live Orca run-start announcement follow-up

Date: 2026-12-03

## Method

The workbench ran on native Hyprland 0.57.2 Wayland at scale 1 on the 3840×2160 display (`xwayland=false`). Orca 51.2 and AT-SPI2 2.62.2 were started before the workbench; the full Orca debug log ran throughout the test. Focus used AT-SPI `Component.GrabFocus`, and activations used Hyprland's `send_shortcut` Return dispatcher. No physical keyboard input or AT-SPI `Action.DoAction` was used.

The built-in 48 V demonstration model was used. The absolute simulation target was temporarily set to 3,601 s and later 1,000,000,000 s to exercise Run Until and Resume. Those were unsaved simulation-control settings; no project or design values were saved. After the test, the workbench and Orca were closed, AT-SPI was restored to its initial `IsEnabled=false`, `toolkit-accessibility` remained `true`, the staged runtime was removed, and the original full-width Ghostty on workspace 1 was restored.

Orca's log records generated speech requests. Speech Dispatcher could not connect because its socket and spawn command were unavailable, so this report makes no claim that audible speech reached a listener or that a person could understand it.

## Results

### Two separate Run 1 hour activations — passed

Each activation was followed by at least three seconds of observation. The full log contained exactly two `Simulation started.` utterances and exactly two `Simulation complete. Results are available.` utterances, in order:

| Activation | Start | Completion | Gap |
|---|---:|---:|---:|
| Run 1 hour 1 | 08:55:49.950820 | 08:55:51.495453 | 1.545 s |
| Run 1 hour 2 | 08:56:36.829887 | 08:56:38.272637 | 1.443 s |

The AT-SPI tree exposed distinct `status bar` nodes for the start and completion text after each run. The Run 1 hour button remained focused after each completed action. No unmatched start was observed in these two activations. The utterance gap is consistent with the existing terminal announcement delay; this test did not separately instrument solver wall time.

### Run Until at 3,601 s — passed

After the one-hour session reached 3,600 s, the target entry showed an AT-SPI Value of 3,601 and the visible field showed `3601`. One Run Until activation produced one `Simulation started.` at 08:59:12.191574 and one `Simulation complete. Results are available.` at 08:59:13.300344, 1.109 s apart. The final AT-SPI status panel read `Complete · reached t = 3601.000 s`; start and completion were separate status bars.

### Pause, Resume, and Cancel — passed

With the temporary target set to 1,000,000,000 s, Run Until announced one start at 09:02:14.734342. Pause was focused and activated promptly; the paused panel read `Paused at t = 6741.000 s · Resume target = 1000000000.000 s`. Orca announced `Simulation paused.` at 09:02:16.349182. Resume was then focused and activated, and Orca announced `Simulation resumed.` once at 09:02:48.966895. Cancel stopped the resumed session; Orca announced `Simulation canceled.` at 09:02:50.817837, and the panel read `Canceled at t = 17493.000 s · session discarded`. The long-target run was deliberately canceled, so no completion was expected for it. The observed start-to-pause and resume-to-cancel intervals were 1.615 s and 1.851 s; the model did not reach battery cutoff.

The ten-digit target wrapped onto two visual lines in the narrow simulation-control entry at the full-screen layout; its AT-SPI Value remained 1,000,000,000 and the run used that target. This is a small layout observation for a future UI review, not a failure of the start or Resume announcements.

### Scope and limitations

This follow-up verifies Orca's generated output requests for repeated Run, Run Until, Pause, Resume, and Cancel on this display/session. It does not verify audible playback, human intelligibility, another display scale, or a different screen reader. Single Step's start and completion were verified in the earlier [live retest](run-start-live-retest.md).

See the concise [speech excerpt](run-start-multi-action-speech.txt). The earlier [clean single-run repeat](run-start-clean-repeat.md) remains useful as an isolated baseline.
