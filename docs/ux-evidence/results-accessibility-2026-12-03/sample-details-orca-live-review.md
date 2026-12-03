# Results sample details — live Orca critic review

Date: 2026-12-03

## Environment and method

The current workbench build was reviewed on native Hyprland 0.57.2 Wayland on a 3840×2160, scale-1 display. Orca 51.2 with AT-SPI2 2.62.2 was staged under `/tmp`; the debug logger was running before a fresh workbench launch. The app was resized to 1000×700 and 1256×756 with Hyprland's window API. A fresh one-hour run produced 3,600 reports and reached 3,600 s.

Interactions used AT-SPI Component focus and Hyprland `send_shortcut` Return, Space, or Tab events. These were generated events, not physical keyboard use. No project/design values were edited or saved. Speech Dispatcher could not connect, so the log records Orca's generated speech requests only; this is not evidence of audible playback or human intelligibility.

## Results at 1000×700

- One Return on `Run 1 hour` started and completed the run. Orca logged one `Simulation started.` and one `Simulation complete. Results are available.` event in order. The accessible status tree exposed each as a separate status bar.
- At the last sample (3600/3600), Previous was enabled and Next was unavailable. After focusing Previous, one Return advanced exactly one report to sample 3599. Two more separate Returns advanced to 3598 and 3597. AT-SPI showed each matching sample index/time; Orca generated exactly one concise `Sample N of 3600 · t = N s` line for each changed sample. No exact report values were repeated on these updates. When focus was first placed on Previous, Orca also spoke the sample Group's 33-word description and the Previous button's 17-word description once. Those descriptions were not repeated on the subsequent sample-change announcements.
- At sample 3597, one Return on `Show exact sample values` exposed a single named AT-SPI `paragraph`, 307 characters, with no child nodes. Orca produced exactly one full-paragraph speech request with the full shortest-round-trip values. The button changed to `Hide exact sample values, expanded`. Its AT-SPI states were Enabled, Focusable, Focused, Sensitive, Showing, and Visible; no standard Expanded state was exported.
- One Return collapsed the disclosure: the Paragraph disappeared and the button name returned to `Show exact sample values, collapsed`. One Return on Previous then advanced exactly once to 3596 and left the disclosure collapsed.
- Repeated expansion did not consistently produce full speech. At sample 3596, Space expanded the disclosure and AT-SPI showed the correct Paragraph values, but Orca did not speak the full Paragraph. The same result occurred after a Return collapse and Return re-expansion. The debug log shows Orca ignored the Paragraph announcement because its object was defunct. The expanded button name was spoken, twice in the Space path. Thus exact data remained available through the AT-SPI tree, but Orca's on-demand speech was reliable only on the first expansion in this session.
- Focus order at sample 3596 with Next enabled was verified by Tab: Previous → Next → the exact-values disclosure toggle → Battery capacity (the following control in this prototype's sequence). At the last sample, Next remained in the accessibility tree without Enabled/Sensitive state; Tab from Previous skipped it and focused the exact-values disclosure toggle. The disabled Next tab skip was verified at 1000×700. The first-sample disabled Previous boundary was not tested.

Screenshots: [initial state](sample-details-initial-1000x700.png), [after run](sample-details-after-run-1000x700.png), [sample 3599](sample-details-nav-1000x700.png), [expanded details](sample-details-expanded-1000x700.png), [collapsed after navigation](sample-details-collapse-nav-1000x700.png), and [last-sample Tab skip](sample-details-last-boundary-1000x700.png).

## Results at 1256×756

The completed result and sample controls were visible. The sample was at 3600/3600, with Next unavailable. Opening Show exact sample values exposed the complete named Paragraph in the AT-SPI tree; the full Paragraph fit in the Results viewport in the screenshot. The expanded button name was present, but this was a repeated disclosure activation in the same Orca session: Orca again ignored the Paragraph announcement as a defunct object and did not produce a full-value speech request.

The 1256×756 screenshot records the collapsed sample panel and the expanded full-precision Paragraph. Sample navigation, keyboard focus order, and the disabled-Next Tab skip were not retested at this size. The disabled Previous boundary remains unverified at both sizes.

See [1256×756 collapsed](sample-details-initial-1256x756.png) and [expanded](sample-details-expanded-1256x756.png).

## Speech log evidence

Curated full Orca debug excerpts, including the ignored defunct Paragraph events, are in [sample-details-orca-speech-excerpts.txt](sample-details-orca-speech-excerpts.txt). Orca speech output here is generated output for inspection; the Speech Dispatcher connection failed, so no audible-playback or human-listening claim is made.

## Cleanup

The workbench and Orca were stopped, and the staged runtime directory was removed. AT-SPI `IsEnabled` is restored to its initial `false`; `toolkit-accessibility` remains `true`. Ghostty returned to its full 3796×2116 logical workspace. No project was saved.

## Open follow-up

Make exact sample values reliably announced on every keyboard disclosure activation in Orca, including after navigating to another sample and at both window sizes. Shorten the sample Group and Previous/Next descriptions so the first focus does not add repeated explanatory prose. Preserve the exact named Paragraph in the tree. Recheck whether the pinned AccessKit/AT-SPI adapter can expose the standard Expanded/Collapsed state. Retest disabled Previous at sample 1.
