# Workbench UX review: round 18

## Scope and setup

Reviewed the project name/path, Save/Open, dirty-state, and replacement-confirmation flow in the workbench built from `bf1e139` (`feat(ui): add project save and open workflow`). The app was rebuilt through `prototypes/workbench-ui/run.sh` before review. All saved files were in `/tmp/electrocad-ux18-run` or `/tmp/electrocad-ux18-run-min`, not in the repository.

The wide review used Xvfb at 1600×1000 with i3 and software rendering. A separate Xvfb session reviewed the 1000×700 minimum client layout. Xorg could not start because `Xorg.wrap` requires a console session, and this host has no Wayland compositor. These are Xvfb interaction/layout checks only; they do not validate native Wayland, hardware rendering, or display scaling.

## Results

**Pass at 1600×1000: project name and Save.** Replaced the default name with `ux18study`; the header and project panel reflected it and showed unsaved state. Save created `electrocad.json` in the scratch directory. Inspecting the file confirmed the V1 format, schema version, and name.

**Pass: path entry and Open.** Changed the field to `uxproject.json` and pressed Enter. The valid project opened and the project panel reported the opened path.

**Pass: unsaved replacement guard.** Changed the design name and selected Open. The confirmation clearly stated that unsaved changes would be replaced and offered Replace and Keep editing. Keep editing retained the draft. After changing nominal voltage from 52 V back to 48 V, reopening and selecting Replace restored the saved 52 V model; the hierarchy, nominal-voltage editor, and next-run-at-t=0 status reflected the loaded project.

**Pass: failed-open preservation.** Opening malformed JSON showed a format error while retaining the loaded project name and 52 V model. Entering a missing path and pressing Enter showed a read error while retaining the active model.

**Defect: project name/path fields do not support normal cursor editing.** Clicking a field, pressing Home, and typing `x` appended the character instead of inserting it at the start. The fields have no visible caret or selection; Ctrl+A clears the entire value, after which the user can retype it. This makes correcting a typo in a long path cumbersome and falls short of the text-input role exposed to assistive technology.

**Minor feedback defect: Keep editing does not show its cancellation notice.** After selecting Keep editing, the visible panel continued to show the generic unsaved-change hint. The intended `Open canceled · current design preserved` notice was not visible, so the action's confirmation was only communicated by dismissing the prompt.

**1000×700 layout: project controls fit, hierarchy needs scrolling.** Name, path, Save, Open, and saved-state labels fit without overlapping. The project section uses enough of the left panel that only the top of the first hierarchy row is visible initially. Scrolling within the panel reveals all four entities, but moves the project controls out of view; no persistent scrollbar or scroll cue is visible. The project name wraps onto two lines at this width. A minimum-size Save/Open click sequence was not completed reliably through XTest, so button activation at 1000×700 remains unverified; the complete workflow above was exercised at 1600×1000.

## Follow-up tasks

1. Replace the custom append-only project fields with keyboard-editable text controls that support caret movement, selection, clipboard paste, and expected Home/End behavior. Keep the accessible name and path descriptions.
2. Rebalance the minimum-height Project/Hierarchy panel so project file controls do not hide the start of the hierarchy, and add a visible scroll affordance when content continues below the fold.
3. Show a brief visible cancellation status after Keep editing, while retaining the unsaved-state indicator.
4. Repeat Save/Open activation checks at 1000×700 and validate native file selection separately if a dialog is added. Keep typed paths as a fallback for Wayland environments where portals are unavailable.

## Screenshots

Temporary evidence is under `/tmp`:

- `/tmp/electrocad-ux18-initial-wide.png` — project controls at 1600×1000.
- `/tmp/electrocad-ux18-name-edited.png` and `/tmp/electrocad-ux18-saved.png` — edited name and saved status.
- `/tmp/electrocad-ux18-confirm.png` and `/tmp/electrocad-ux18-keep.png` — unsaved confirmation and Keep editing result.
- `/tmp/electrocad-ux18-confirm-52v.png` and `/tmp/electrocad-ux18-replaced-52v.png` — changed design before and after loading the saved 52 V value.
- `/tmp/electrocad-ux18-path-open.png` — successful open through an edited file path.
- `/tmp/electrocad-ux18-invalid-open.png` and `/tmp/electrocad-ux18-missing-open.png` — malformed and missing-file errors.
- `/tmp/electrocad-ux18-caret-test.png` — Home followed by typing appends at the end of the path.
- `/tmp/electrocad-ux18-initial-min.png` and `/tmp/electrocad-ux18-scrolled-min.png` — minimum layout before and after scrolling the left panel.

## Limits

This review did not use native Xorg or Wayland, a hardware GPU, high-DPI scaling, or a screen reader. Save/Open button activation at 1000×700 remains unverified. The typed-path workflow does not include a native file picker; that is an explicit current limitation, not a failure of the validated JSON persistence boundary.
