# Independent native Wayland review — symbolic route attachments

**Date:** 2026-12-06
**Result:** Wide-size authoring and V5 persistence passed. Follow-up is required for compact chooser visibility, compact label wrapping, and stale validation context after role changes. Do not close P1 #44 until those findings are addressed and retested.

## Environment and method

- Hyprland 0.57.2, native Wayland (`xwayland=false`), HDMI-A-1 at 3840×2160 and scale 1.
- Ran the current Workbench build at exact client sizes 1256×756 and 1000×700.
- Used a disposable V5 project with a 3-point outbound and return route and no initial route attachments. Battery-positive was explicitly located at `(0, 0, 0) m`, coincident with the outbound Start; Load A was explicitly located at `(1, 0, 2) m`, coincident with the outbound End. The file is [`baseline-routed-located-v5.json`](baseline-routed-located-v5.json). This exercised coordinate coincidence without an authored association.
- Opened the project through the Workbench Open action and native GTK file picker. AT-SPI actions and Hyprland-generated keyboard events were used; no physical input or spoken screen reader was used.
- The initial route-attachment panel view and chooser evidence is in [`outbound-associations-visible-1256.png`](outbound-associations-visible-1256.png), [`chooser-start-1256.png`](chooser-start-1256.png), and the paired AT-SPI snapshots. The compact observations are in [`outbound-end-controls-1000.png`](outbound-end-controls-1000.png), [`chooser-end-1000.png`](chooser-end-1000.png), [`chooser-tab-1000.png`](chooser-tab-1000.png), and [`chooser-shift-tab-1000.png`](chooser-shift-tab-1000.png).

## Wide layout: 1256×756

The initial Outbound Properties view showed **No symbolic association** for both saved route endpoints even though terminal-location symbols occupied the same coordinates. The editor did not infer a reference from overlap. Its card says that the data is metadata and does not establish physical contact, electrical connectivity, a netlist, or current direction. AT-SPI descriptions for the endpoint actions and all four named terminal choices carry the same limits.

The Start chooser displayed Battery positive, Battery negative, Load A, Load B, and Cancel. Battery positive initially had focus and a visible outline. Tab moved in order through Battery negative, Load A, Load B, and Cancel; Shift+Tab returned to Load B. The AT-SPI tree exposed each button name, description, bounds, enabled state, and focused state. Cancel returned to the two empty endpoint associations without changing the project.

After opening Start with AT-SPI Click, Space on the initially focused Battery-positive option authored `Outbound Start → Battery positive`. The inspector showed **Symbolically associated with Battery positive** and a status message; the project became dirty. A duplicate attempt to attach the same Battery-positive terminal to Outbound End was rejected. The complete validation error remained in a visible orange status and AT-SPI exposed it. The saved Start association remained present.

Valid End add (`Load A`), change (`Load B`), and remove actions succeeded. Saving through the Workbench **Save** control changed only `project.route_attachments`: the saved file contains one `Outbound Start → Battery positive` record. Project name, schema version, model, route geometry, and terminal locations equal the baseline. The UI remained at simulation time zero with the result metrics unavailable. The center viewport crop was pixel-identical before and after authoring (720×435, zero changed pixels), confirming the metadata did not change rendering.

I reopened the saved file through the Workbench **Open** control and native GTK picker. The Workbench loaded the explicit Start association from V5; the model and terminal locations still match the baseline, and result metrics remained unavailable at t=0. Evidence: [`saved-after-start-association-v5.json`](saved-after-start-association-v5.json), [`project-reopened-v5-1256.png`](project-reopened-v5-1256.png), and [`project-reopened-v5-1256.json`](project-reopened-v5-1256.json).

### Finding W1 — validation error and chooser persist across role changes

After the duplicate End attempt, I selected Return. Return Properties displayed the Outbound-End `BatteryPositive is attached more than once` validation error even though that candidate had been rejected and Return had no attachment. Returning to Outbound restored the previously open End chooser and its stale error. This makes the feedback appear to belong to the newly selected role and can reopen a chooser the user left behind. See [`switched-return-after-error-1256.png`](switched-return-after-error-1256.png) and [`outbound-after-error-1256.png`](outbound-after-error-1256.png). Clear validation feedback and close the chooser when selection changes, or scope both states to the role/endpoint that produced them.

## Compact layout: 1000×700

After reopening the saved V5 file and selecting Outbound, Properties required four downward inspector-scroll actions to reach the lower endpoint controls. The End action was reachable, and opening it placed its chooser in the Properties panel. The Terminal choices remained available through AT-SPI.

### Finding C1 — first chooser option is clipped and cannot be brought into view

Opening the End chooser initially focuses Battery positive, but the Properties scroll viewport clips nearly the entire first option. Its label and focus ring are not visible in the screenshot; only a narrow lower edge of its button is shown. AT-SPI reports the option as focused/showing with bounds `[811, 303, 156, 29]`, but those bounds do not describe the parent scroll clipping. Tab moves to Battery negative, which is fully visible with a visible focus ring. Shift+Tab returns focus to Battery positive without scrolling it into view, so focus again has no visible indication. See [`chooser-end-1000.png`](chooser-end-1000.png), [`chooser-tab-1000.png`](chooser-tab-1000.png), and [`chooser-shift-tab-1000.png`](chooser-shift-tab-1000.png). Make the focused option visible when the chooser opens and when keyboard traversal returns to it.

### Finding C2 — endpoint association labels wrap into fragments

In the 184 px-wide inspector, the saved Start row’s “Symbolically associated with Battery positive” copy breaks into fragments of roughly three to five characters per line around its Change/Remove controls. The card is difficult to scan and part of it is clipped at the available compact scroll position. The empty End row also wraps, though its action remains reachable. See [`outbound-end-controls-1000.png`](outbound-end-controls-1000.png). Reflow association details and actions for the compact inspector, for example by stacking the controls below the value.

## Data and physics boundaries

- Coordinate coincidence alone produced no attachment. Attachments changed only after a named terminal was explicitly chosen.
- The Workbench and AT-SPI text identify the associations as metadata and disclaim contact, connectivity, netlist, and current-direction meaning.
- A successful metadata edit did not change the project’s model, route geometry, or terminal-location data. The tested viewport crop did not change. No run was started, so result metrics remained unavailable and there was no energy ledger to compare.
- A no-route project was not exercised natively in this pass; automated TestPlatform coverage is recorded in the implementation report.

## Cleanup

Closed the Workbench and GTK portal. Restored workspace 1, the original tiled Ghostty window at `(22, 22)` with size 3796×2116, and the initial cursor at `(1141, 509)`. Toolkit accessibility and AT-SPI returned to false; the screen-reader preference stayed false. The disposable working fixture was restored to its empty-attachment baseline. See [`environment-original.json`](environment-original.json), [`environment-before.json`](environment-before.json), and [`environment-after.json`](environment-after.json).

Screenshots and JSON AT-SPI snapshots in this folder are native Wayland evidence. Synthetic input was used throughout; Orca speech and physical devices were not tested.
