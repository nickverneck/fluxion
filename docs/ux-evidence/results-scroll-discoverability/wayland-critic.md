# Results scroll discoverability: native Wayland retest

**Result: pass** for the tested Results scrolling and keyboard focus paths on the final focus-observer build.

## Environment and data

- Native Hyprland Wayland session, workspace 4; app was launched from `/tmp/electrocad-results-scroll-review` with no project fixture save.
- Tested the exact client sizes **1000×700** and **1256×756**.
- Used the default completed one-hour run: 3600.000 s, 3600 reports, current 1.992 A, terminal voltage 47.841 V, SOC 90.04%, wire temperatures 25.33/25.33 °C, raw residual −2.9760606e−8 J. The residual tolerance remained explicitly unset.
- An accidental click on Run 1 hour while establishing a focus path started a second identical run (title became RUN #2). The reported output values and completed-run data were unchanged. All later keyboard and scroll checks were performed without activating simulation controls.

## Compact: 1000×700

- The pinned cue `Results · Home: plots · End: ledger + tolerance`, position, and Up/Down controls stayed visible at the top of the Results panel while its content scrolled. The cue fit without clipping.
- With Results focused, Home returned to the plot header (`top`); End reached the numerical ledger and tolerance panel (`bottom`). The tolerance panel and required controls were visible together at the bottom.
- Reverse focus from Results showed a visible ring on Viewport, then Apply; continued reverse traversal showed Relative and Absolute tolerance fields. Each target was brought into view. The completed-state path from Run 1 hour through the target field and enabled Single Step to Absolute also revealed the field and showed its focus ring, covering the disabled action buttons between them.
- Up moved from the bottom to the middle; Down returned to the bottom. Wheel input over the Results ledger moved Results content while the pinned cue remained fixed. The project hierarchy, property panel, simulation controls, completed time, and result cards stayed unchanged during those scroll-only actions.

## Wide: 1256×756

- The pinned cue, current position, and both scroll controls fit. At this size the full tolerance card was visible when at the bottom; the right-side property panel did not overlap the Results viewport.
- With Results focused, Home reached the plots and End reached the final ledger and tolerance section (`bottom`).
- Shift+Tab focused Viewport visibly, then the next Shift+Tab focused Apply with a visible ring and the tolerance card in view.

## Limitations

- Home/End while Viewport was selected was not retested; this is covered by the source-level focus gating review, not this native interaction check.
- No screen reader was available, so spoken accessible names/position announcements were not evaluated.
- Camera motion was not directly measured. Scroll input was applied over the Results ledger, and visible non-Results panels and completed simulation values did not change.

## Screenshots

All captures are in [`screenshots/`](screenshots/). The filenames identify the viewport size and state: compact Home/End and focus path, compact scroll buttons/wheel, and wide pinned/Home/End/reverse-focus states.
