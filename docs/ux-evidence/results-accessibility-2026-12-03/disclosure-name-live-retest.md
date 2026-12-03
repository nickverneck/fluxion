# Sample and chart disclosure names — focused Orca retest

Date: 2026-12-03

## Environment and method

The workbench ran on native Hyprland 0.57.2 Wayland at 1000×700 on a 3840×2160 scale-1 display. Orca 51.2 (rev 41ae4a543) and AT-SPI2 2.62.2 were running before the fresh app launch with debug speech capture active. The demo completed at 3600 s with 3,600 reports. Focus used AT-SPI Component `GrabFocus`; Return events used Hyprland 0.57's Lua `send_shortcut` dispatcher. These were generated events, not physical keyboard input. No design values or project files were edited or saved.

The sample and Current chart buttons both exported `Expandable` with the appropriate `Expanded`/`Collapsed` state. Their accessible names omitted the state word. Orca spoke each state once in the combined control utterance, for example `Hide exact sample values expanded`; it did not say `expanded expanded`. The exact sample Paragraph produced one complete full-precision speech request on expansion.

The Current chart detail Paragraph still has a repeated-open failure. Its first expansion spoke the full 510-character description. After collapse, reopening emitted an announcement event to an object Orca considered defunct; no second full-paragraph speech request was produced. The Current button's own name and state were spoken correctly on both transitions. This matches the existing chart-detail reliability follow-up and indicates that chart detail content needs the same stable live-node treatment as sample details.

The retest covered 1000×700 only. It did not repeat the new wording at 1256×756 or test disabled Previous at the first sample. Speech Dispatcher was unavailable: the debug log shows Orca-generated speech requests, not audible playback or human intelligibility. The staged session ended with an XKEYBOARD `BadValue` while Orca cleaned up its keyboard map; the debug log completed. This did not prevent app interaction or AT-SPI state checks.

## Sample toggle

The closed button name was `Show exact sample values`; AT-SPI reported `Expandable` and `Collapsed`. After Return, the name became `Hide exact sample values`; AT-SPI reported `Expandable` and `Expanded`. Orca generated one complete paragraph announcement containing current, terminal/load voltages, and both end-of-step temperatures. A Return collapse restored the Show name and Collapsed state. Speech included the action name and mapped state once each, with no duplicated state word.

## Current chart toggle

The closed button name was `Show exact data details for Current chart`; AT-SPI reported `Expandable` and `Collapsed`. The first Return exposed and announced the full Current chart detail paragraph. After collapse, Return reopened the details and changed the AT-SPI button back to `Expanded`, but Orca logged `Ignoring defunct object` for the paragraph announcement. The accessible name/state remained single-spoken (`Hide exact data details for Current chart expanded`).

## Cleanup

The workbench and Orca were stopped. The runtime cleanup removed the staged prefix and restored the observed dconf values to explicit `true` for both `/org/a11y/bus/IsEnabled` and `/org/gnome/desktop/interface/toolkit-accessibility`. Ghostty returned to its full-width workspace. No project was saved.

See the [curated speech excerpt](disclosure-name-live-speech-excerpt.txt) and the [sample disclosure reliability retest](sample-details-reliability-retest.md).
