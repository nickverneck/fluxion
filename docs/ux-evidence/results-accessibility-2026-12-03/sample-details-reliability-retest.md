# Results sample disclosure — persistent Orca retest

Date: 2026-12-03

## Environment and method

The workbench ran on native Hyprland 0.57.2 Wayland (`xwayland=false`) at scale 1 on HDMI-A-1 (3840×2160). Orca 51.2 (rev 41ae4a543) and AT-SPI2 2.62.2 ran before and during a fresh prototype launch. The client was resized to 1000×700 and 1256×756. The built-in demonstration completed at 3600 s with 3,600 retained reports.

Interactions used AT-SPI `Component.GrabFocus` and Hyprland 0.57 Lua `send_shortcut` Return, Space, and Tab events. They were generated keyboard events, not physical keyboard input. No design or project values were edited or saved. Speech Dispatcher could not connect, so Orca's debug speech requests do not establish audible playback or human intelligibility.

## Persistent exact-values disclosure

At 1000×700, the closed exact-values Paragraph remained present in the AT-SPI tree with an empty accessible name. Its AT-SPI object path stayed the same through expand, collapse, sample navigation, and reopen:

`/org/a11y/atspi/accessible/0/101948102723805204062019991200447070208`

One Return opened the disclosure and exposed the full shortest-round-trip values in the Paragraph name. Return collapsed it to an empty name without removing the object. Reopening with Return announced the complete paragraph again. The same behavior was repeated after Previous changed the selected sample 3600→3599, and with a Space collapse/reopen cycle. A later sample change to 3597 and open at 1256×756 also announced the complete paragraph. Five observed openings each produced exactly one full 307-character paragraph `SPEECH OUTPUT` event; no repeated full-value event or defunct-object announcement was observed for this paragraph.

AT-SPI exposed `Expandable` plus `Expanded` while open and `Expandable` plus `Collapsed` while closed. The expanded state changed on every toggle. At 1256×756, the full text fit in three visible lines; screenshots show the collapsed and expanded states. At 1000×700 the empty closed node remained present and the open event delivered full speech; this run did not capture an expanded screenshot at that size.

## Sample navigation and boundaries

Previous changed the selected sample exactly once per Return: 3600→3599→3598→3597. Navigation closed the disclosure and left the persistent Paragraph empty. After waiting for focus to settle, Orca announced the concise update `Sample 3597 of 3600 · t = 3597 s` without report measurements. In one immediate focus-then-activate sequence, Orca rate-limited the live sample-position event (`Ignoring object:announcement due to multiple instances in short time`); a later activation after a two-second delay produced the concise sample/time speech. Previous itself spoke its short description, `Moves only the selected report sample.`

At sample 3600, Next was in the AT-SPI tree without `Enabled` or `Sensitive`. Tab from Previous skipped Next and focused Show exact sample values. The first-sample disabled Previous boundary was not retested.

## Wording change after this capture

In this live capture, Orca appended the mapped expanded/collapsed state after the button name, which already included the same state word. It therefore said “Show exact sample values, collapsed collapsed” and “Hide exact sample values, expanded expanded.”

The follow-up source change names the sample toggle “Show exact sample values” or “Hide exact sample values”, and chart detail toggles use the corresponding Show/Hide action names. AT-SPI state supplies the expanded/collapsed cue. A focused Orca retest at 1000×700 confirmed that the sample and Current chart controls speak the state once without duplicate wording. Reopening the Current chart Paragraph still produces a defunct-object announcement; see the [name and chart follow-up retest](disclosure-name-live-retest.md).

## Evidence

- [1256×756, disclosure collapsed](sample-details-retest-collapsed-1256x756.png)
- [1256×756, disclosure expanded](sample-details-retest-expanded-1256x756.png)
- [1256×756, final sample boundary](sample-details-retest-final-1256x756.png)
- [1000×700, final sample boundary](sample-details-retest-final-1000x700.png)
- [Curated Orca speech excerpts](sample-details-retest-speech-excerpts.txt)

## Cleanup

The workbench and Orca were stopped. The staged Orca runtime was removed. AT-SPI `IsEnabled` was restored to its initial `false`; toolkit accessibility remains `true`. Hyprland returned to the original full-width Ghostty window on workspace 1. No project was saved.
