# P3 #60: native Results Y-range explanation review

## Outcome

The relocated Y-range explanation is fully visible at the initial Results scroll position at both client sizes. At 1000×700, its painted pixel bounds are `[187,283,751,307]` inside the Results viewport `[176,121,602,360]`; at 1256×756, the caption bounds are `[252,264,859,288]` inside `[244,121,712,412]`. The [compact](results-top-1000x700.png) and [wide](hour-run-complete-1256x756.png) screenshots show the full sentence above the first chart row. The rule is 5% of data span for varying values and, for near-constant values, 5% of the largest of 1 unit and the absolute data minimum and maximum. The captured binary used older ambiguous wording; see the clarification below.

The one-hour run completed with 3,600 retained reports through 3,600 s. Outbound and Return Cu AWG12 current-density series, A/m², displayed time and Y ranges, the 100 px graph region, and the lumped-average/local-cylinder distinction remained visible. At both sizes, Tab and Shift+Tab traversed all four chart groups and their disclosures; density details, exact-sample focus, and reverse focus return worked. The [compact](group-tab-4-1000x700.png) and [wide](group-tab-4-1256x756.png) density focus captures show the chart groups after reveal. The compact density group bounds were `[176,197,602,246]` in the `[176,121,602,360]` viewport; the wide group was `[244,197,712,312]` in `[244,121,712,412]`.

### Padding wording clarification

This review's source SHA and binary SHA below are historical. That binary described near-constant padding as “5% of max magnitude floored at 1 unit,” which can imply that padding itself has a 1-unit minimum. The code actually computes `5% × max(1 unit, |minimum|, |maximum|)` for near-constant data. Thus zero-valued data gets ±0.05 unit of padding. The P3 #61 implementation clarifies that order in the visible caption, chart-group description, and expanded details. Raw AT-SPI captures, screenshots, and logs remain unchanged because they record the older binary's output.

The compact focus comparison records an unchanged project title, completed run state, selected sample, 3,600 reports, and exact values for all eight cumulative ledger rows. See [the state comparison](state-invariance-1000x700.json). Sample navigation was performed before that comparison; it did not alter the cumulative ledger. Wide snapshots are in the `group-sample-next-1256x756.json` and `exact-sample-focus-1256x756.json` files.

## Accessibility follow-up (P3 #61)

The literal visible Y* caption is not exported as a standalone AT-SPI text node at either size. The focused chart group's accessible name gives its series, report count, time range, displayed Y range, and units; its immediate description explains the lumped current-density series but not the Y-padding rule. Expanding the chart details exposes the full chart paragraph, including the exact 5% padding and near-constant rule, using the older ambiguous wording documented above. P3 #61 adds the clarified scale expression to the focused group description. See [the accessibility tree comparison](accessibility-description-1000x700.json). The backlog tracks this separately as P3 #61.

## Build and restoration

- Reviewed source SHA-256: `f1a0fde5e916bd848c9905fceb9c4c4488e4aef39b0a8bdba79e500b1e4d488d`.
- Binary SHA-256: `56746ce480fcd1dc81176af3ebebd6bf46c5a1a610c1579e9a667db316693964`.
- Native client: PID 974695, `/home/nick/dev/fluxion/target/workbench-ui/debug/electrocad-workbench-prototype`, `xwayland=false`, Hyprland 0.57.2, Wayland `wayland-1`, scale 1.
- An initial background launch exited before the driver attached; it produced no app log and changed no desktop state. The verified review used the direct binary in a foreground retained process.
- The app closed without saving. Active workspace, monitor configuration, cursor, and original client identities matched. Toolkit accessibility, Orca preference, and `org.a11y.Status.IsEnabled` returned to their original disabled values. The Chrome window title changed only because its live market quote updated; the same Chrome client and workspace remained.
- Compositor-injected keyboard input was used. Physical keyboard use and spoken Orca output were not tested.

The SHA-256 manifest covers the screenshots, AT-SPI snapshots, input logs, process provenance, before/after desktop state, and this report.
