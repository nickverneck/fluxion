# Chart detail Paragraphs — persistent-node Orca retest

Date: 2026-12-03

## Environment and method

The workbench ran on native Hyprland 0.57.2 Wayland (`xwayland=false`) at scale 1 on a 3840×2160 display. The app was tested at 1000×700 and 1256×756. Orca 51.2 (rev 41ae4a543) and AT-SPI2 2.62.2 were started before the app with debug speech capture enabled. The built-in one-hour run completed at 3600 s with 3,600 reports.

Disclosure buttons were focused through AT-SPI Component `grab_focus()` and activated through their AT-SPI Action `click`. These are generated accessibility actions, not physical keyboard input. No project or design values were changed or saved. Speech Dispatcher was unavailable; Orca debug speech requests do not establish audible playback or human intelligibility.

## Results

All three chart detail Paragraphs passed at both acceptance sizes. Each was opened, collapsed, then reopened twice at each size. Across those 12 opens, Orca logged exactly one complete full-description speech output per activation, with no chart Paragraph `Ignoring defunct object` event. One additional Current chart open preceded the new-run reset check, for 13 full Paragraph speech outputs total.

| Chart | Stable AT-SPI object path | Full description length | Data-derived content |
|---|---|---:|---|
| Current | `/org/a11y/atspi/accessible/0/194258054946504636887785721377914355712` | 510 chars | 3,600 samples, Circuit current, 1–3,600 s, full-precision displayed range 1.8920156510643846–2.0911776344583757 A, axis-padding and min/max-envelope assumptions |
| Terminal/load | `/org/a11y/atspi/accessible/0/184615566340677858054322217586901647360` | 520 chars | 3,600 samples, Battery terminal and Load, 1–3,600 s, full-precision displayed range 47.79617395032622–47.8427913286693 V, axis-padding and min/max-envelope assumptions |
| Wire temp | `/org/a11y/atspi/accessible/0/294307259525187183723829944718362411008` | 602 chars | 3,600 samples, Outbound/Return copper AWG12, 1–3,600 s, full-precision displayed range 24.985586203025107–25.343502534011748 °C, axis-padding, min/max-envelope, and post-step semantics |

For every chart, the same Paragraph path remained present while closed and open. Its accessible name and description were empty while closed; opening restored the complete data-derived description. The button exported `Expandable` plus `Collapsed` or `Expanded`, and its name used only the Show/Hide action wording. The surrounding chart name, sample count, time range, and rounded Y range stayed unchanged through disclosure actions.

At 1000×700, the complete Paragraph was present in AT-SPI and Orca spoke it fully, though long text extends below the visible Results viewport and needs scrolling to inspect visually. At 1256×756, the full text fit in the Results area; the Wire temp screenshot shows the full post-step ending.

## Result replacement

With Current details expanded at 1256×756, one more Run 1 hour action began a fresh session. The same Current Paragraph path immediately returned to an empty name and the toggle became Collapsed. After the new run completed, the Paragraph remained empty and collapsed. The Orca log contains a second start/completion pair. A system GI AT-SPI client printed unknown-signature warnings during the whole-tree update, but subsequent state and name queries succeeded.

## Speech-event note

For AT-SPI Action `click`, the debug log contains a state-only `expanded`/`collapsed` speech request and a separate button utterance that also ends with that state, for example `Hide exact data details for Current chart expanded`. This may duplicate the state word for this Action-click path. The prior keyboard-driven name retest observed one combined name/state utterance; keyboard activation was not repeated here, so compare the two activation paths before changing the control copy again.

## Evidence

- [Current details, 1000×700](persistent-current-1000x700.png)
- [Terminal/load details, 1000×700](persistent-terminal-1000x700.png)
- [Wire temp details, 1000×700](persistent-wire-temp-1000x700.png)
- [Current details, 1256×756](persistent-current-1256x756.png)
- [Terminal/load details, 1256×756](persistent-terminal-1256x756.png)
- [Wire temp details, 1256×756](persistent-wire-temp-1256x756.png)
- [Curated Orca speech excerpts](persistent-node-speech-excerpts.txt)

## Cleanup

The app and Orca were stopped and the staged Orca runtime was removed. Both observed dconf values were restored to explicit `true`: `/org/a11y/bus/IsEnabled` and `/org/gnome/desktop/interface/toolkit-accessibility`. Ghostty returned to its original full-width tiled state. No project was saved.
