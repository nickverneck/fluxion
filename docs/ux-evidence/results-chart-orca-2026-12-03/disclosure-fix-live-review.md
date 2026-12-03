# Results chart disclosure fix — live Orca review

## Environment and method

Reviewed the current workbench build on native Hyprland 0.57.2 Wayland at scale 1 (`xwayland=false`) on a 3840×2160 display. The app ran at 1000×700 and 1256×756. Orca 51.2 and AT-SPI2 2.62.2 were staged in `/tmp`; no host packages or project files were changed. `toolkit-accessibility` was `true` before and after. Orca's debug log records its generated speech. Speech Dispatcher could not connect, and the HDMI PipeWire sink was suspended, so this review makes no audible-playback claim.

The default one-hour run was started with keyboard Return and completed at 3,600 s with 3,600 reports. Results navigation used keyboard Tab. Each details disclosure was opened with keyboard Return or Space; the Results-down button was focused through AT-SPI Component focus and activated by keyboard Return to inspect the lower text. No project was saved or design value edited.

## Accessibility tree and announcements

Each chart retains a concise accessible name containing its actual series, 3,600 reports, data-time bounds, displayed Y range, and unit. At 1000×700, Orca generated one concise speech-output event on focus for each chart.

Opening a details button now adds a separate AT-SPI `paragraph` node. Its accessible name contains the complete data-derived description, including full-precision ranges, the min/max rendering rule, axis padding, and (for Wire temp) post-step semantics. The node reports `ENABLED`, `SENSITIVE`, `SHOWING`, and `VISIBLE`; it is not a focus stop. Buttons change their names from `Show exact data details for …, collapsed` to `Hide exact data details for …, expanded`. AT-SPI did not report a standard Expanded/Collapsed state bit, so the state word in the button name is currently the observable fallback.

All three paragraphs were present in the live tree at both window sizes. Keyboard expansion produced one full Orca debug `SPEECH OUTPUT` event for Current at 1000×700 and 1256×756, Terminal/load at 1256×756, and Wire temp at 1000×700. Terminal/load was also keyboard-expanded and its complete paragraph was present at 1000×700. At 1256×756, Wire temp's full paragraph remained available and visible in the tree after keyboard re-expansion, but Orca announced only the button name on that re-expansion; consistent full-paragraph speech for that one size/action remains open. Speech output here is a debug log, not verified audio.

See [Current at 1000×700](19-current-details-expanded-1000x700.png), [Terminal/load at 1000×700](20-terminal-load-details-expanded-1000x700.png), [Wire temp at 1000×700](22-wire-temp-details-expanded-1000x700.png), and [the lower Wire temp text after one Results-down step](23-wire-details-scroll-down-1000x700.png). At 1256×756, [Current](25-current-details-expanded-crop-1256x756.png), [Terminal/load](26-terminal-details-expanded-crop-1256x756.png), and [Wire temp](27-wire-details-expanded-crop-1256x756.png) show the opened details.

## Scroll and clipping finding

Expanding a disclosure automatically scrolls Results from `top` to `middle` and puts the paragraph's beginning in the viewport. At 1000×700, however, the Results viewport is about 359 px high while the Current and Terminal/load paragraphs are about 434 px and Wire temp is about 510 px. Their lower text is initially clipped. One keyboard activation of **Scroll Results downward** (a 160 px step) exposes each paragraph's ending; scrolling upward returns to its beginning. The whole text is therefore reachable through the visible Results scroll controls, but it does require an extra scroll at this size.

At 1256×756, the paragraphs are about 358 px (Current and Terminal/load) and 396 px (Wire temp), within the roughly 413 px Results viewport when the newly opened details are positioned at their start. Repeated expansion can preserve a middle scroll offset, so an earlier paragraph's first lines may be above the viewport until Results is scrolled upward.

Keep a separate UX follow-up to make long details readable at 1000×700 without an extra Results scroll, such as a wider disclosure region or an overlay. Keep another follow-up to expose a standard AT-SPI Expanded/Collapsed state bit and make full-paragraph speech consistent for Wire temp at 1256×756.

## Evidence limits

Interactions used synthetic Hyprland keyboard shortcuts and AT-SPI Component focus. No physical keyboard or human listening was used. The project stayed unsaved. Orca logs and screenshots are observational evidence only; they do not validate physics beyond the completed demo report values.
