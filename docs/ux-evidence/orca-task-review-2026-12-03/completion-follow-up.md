# Orca completion-announcement follow-up — 2026-12-03

## Findings and fixes

A fresh Orca 51.2 review first confirmed that design values and blank optional tolerances were spoken correctly, but the one-hour run's completion was not. The original detailed progress label was a polite live region and emitted repeated announcements; Orca suppressed the final completion event.

The workbench then moved detailed progress to an accessible, non-live Group and added a separate polite Status for terminal states. A follow-up run still failed: Results/sample child-tree announcements arrived at the same time, and Orca suppressed “Simulation complete. Results are available.” That test used AT-SPI `Action.DoAction`, and Orca's focus manager reported the window frame at completion, so it did not establish retained Run focus. See the [failed live retest](completion-live-retest.md) and its [speech excerpt](completion-live-retest-speech.txt).

The implementation now waits one second after result delivery before publishing the concise terminal Status. A generation/status guard drops delayed messages when a newer run or state supersedes them. Detailed progress remains available without generating live announcements. Cancellation messages also preserve a concurrent solver error or battery cutoff.

## Successful keyboard-style retest

A fresh Orca 51.2 review on native Hyprland Wayland at 1000×700 focused **Run 1 hour** through AT-SPI `Component.GrabFocus`, then activated it by sending Return through Hyprland's [`send_shortcut` dispatcher](https://wiki.hypr.land/0.57.0/configuring/core/dispatchers/). The run completed at 3,600 s with 3,600 reports. Orca spoke “Simulation complete. Results are available.” exactly once after the one-second delay, and its focus manager reported Run 1 hour immediately before and after the announcement. Two earlier Results-tree announcements were suppressed, but the delayed terminal message was spoken.

The same review reconfirmed that Orca speaks AWG `12`, outbound initial temperature `25`, and shared ambient temperature `25`. Blank absolute and relative tolerances had empty Text, no Value interface, and were spoken as Optional.

- [Successful retest report](completion-live-debounce-retest.md)
- [Focused Orca speech excerpt](completion-live-debounce-speech.txt)
- [1000×700 screenshot](completion-live-debounce-retest.png)

## Remaining accessibility work

There is no explicit live run-start announcement; opening the engineering workflow clearly is still a separate follow-up. Chart-group navigation and shorter repeated sample narration also remain open under [the task review](critic-report.md). This validation used synthetic Hyprland keyboard input and Orca speech logs; it did not use a physical keyboard or include human-rated listening.
