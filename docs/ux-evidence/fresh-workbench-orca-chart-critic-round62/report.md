# Fresh Orca chart-focus critic pass

**Result:** All four charts were keyboard-focusable at both tested window sizes. Each chart's accessible description contains its Y-axis padding explanation once in the Workbench accessibility tree. Orca 51.2 puts that description twice into a single focus speech request for every chart tested.

## Observations

| Window size | Charts focused | Description in app tree | Orca focus request |
|---|---:|---:|---:|
| 1000×700 | Current, terminal/load, temperature, current density | One exact description occurrence per chart | One request per chart; full description repeated twice |
| 1256×756 | Current, terminal/load, temperature, current density | One exact description occurrence per chart | One request per chart; full description repeated twice |

The same duplication affects existing chart semantics as well as the new Y-padding sentence. Orca's debug trace for Current shows its focus speech generator appending the accessible description twice, followed by one `SPEECH OUTPUT` request containing the duplicate. The app tree audit finds a single focused panel, one child, and one description field per chart, so the evidence points to Orca presenting the one description twice rather than duplicate chart content in the app tree. This is an observed Orca 51.2 interaction; the review did not inspect Orca source or prove the underlying defect.

The chart descriptions were focus-announced at both sizes. The focused chart and surrounding chart area remained visible in the captured states; no clipping or other actionable layout issue was found in this limited pass. Focus traversal and sample navigation did not alter the project or save design changes.

## Follow-up

Investigate the repeated accessible-description path in Orca 51.2 or the AccessKit-to-AT-SPI presentation boundary, preserving the chart descriptions' useful semantics. Recheck generated requests and audible playback after a fix. The density chart's long model-limit description is especially burdensome when repeated, but shortening it in the app would hide useful scientific qualifications and should not be the first workaround.

## Evidence and limits

- `tree-description-audit.json`: all eight focused states; one exact description occurrence per chart in the accessibility tree.
- `speech-excerpts.txt`: one captured Orca `SPEECH OUTPUT` request per chart and window size, with duplicate counts.
- `orca-generator-excerpt.txt`: compact Orca debug trace showing description-generation and speech aggregation for Current.
- `focus-*.json` and `start-*.json`: AT-SPI snapshots; matching `.png` files are screen captures at each tested state.
- `runtime-identity.json`: versions, source/binary identifiers, sizes, selected sample, and session status.

Speech Dispatcher was not connected, so audible speech was not verified; findings are based on Orca's generated requests and debug log. This was a focused chart-navigation review, not a full accessibility audit.

## Cleanup and restoration

The Workbench and staged Orca were stopped without saving. The active
workspace returned to 1; HDMI-A-1 geometry, the cursor, and all original
clients' workspace assignments and positions match the recorded baseline.
Toolkit accessibility, screen-reader preference, and AT-SPI enabled state are
all `false` again. Neither process remains. The machine-restoration comparison
is recorded in [restoration-check.json](restoration-check.json).
