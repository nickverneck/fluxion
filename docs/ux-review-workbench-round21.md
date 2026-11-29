# Workbench UX review: round 21

## Scope and setup

Fresh task-based review of compact Project actions and typed-path Save/Open. Rebuilt and ran the current prototype with Xvfb+i3 and Mesa software rendering at 1000×700 and 1600×1000, using separate scratch working directories under `/tmp/electrocad-ux21-min` and `/tmp/electrocad-ux21-wide`. Xorg still rejects this non-console shell, and no Wayland compositor is available; this is not native compositor, hardware-GPU, high-DPI, or screen-reader validation.

The XTest helper sent explicit key-down and key-up events for each character. This produced the expected paths and project names; the earlier malformed text entry was not reproduced with this input method. Paths were confirmed by saved feedback and by inspecting the resulting JSON file.

## Results

**Pass at 1000×700: Path disclosure opens.** From the initial collapsed view, the measured Path button center was (142, 182). Clicking it revealed the file-path field and changed the action to Hide. Save/Open remained on one line. The compact `Name` field label wraps as `Nam` / `e`.

**Pass at 1000×700: Save writes the selected path.** Entered `round21-save.json`, activated Save, and saw Saved feedback. The scratch file existed and contained a complete 957-byte schema-v1 project JSON with the expected 48 V demo model.

**Pass at 1000×700: dirty Open, Keep editing, and Replace.** Changed the project name to `Dirty design` and selected `open-target.json`. Open showed the replacement warning with that path visible. Keep editing dismissed the warning, displayed exactly one cancellation notice, and retained `UNSAVED CHANGES`. Repeating Open and choosing Replace loaded the scratch project named `Round 21 target`; the hierarchy showed its 52 V battery.

**Pass at 1000×700: missing and malformed Open errors preserve the active model.** Opening `missing.json` showed a read error; opening `malformed.json` showed a JSON parse error. In both screenshots the current project remained `Round 21 target` and the hierarchy still showed 52 V. This scenario had no previous simulation results to test for retention.

**Pass at 1000×700: repeated Save errors refresh the feedback.** Saving into a nonexistent `__missingA__` directory showed the first write error. Changing the path to `__missingB__/f.json` and saving again replaced it with the second path's error.

**Pass at 1600×1000: wide Save and Replace.** Save wrote `wide-save.json`. After changing the name to `Wide dirty` and selecting `wide-target.json`, Open displayed the replacement warning. Replace loaded `Round 21 wide target` at 52 V and showed Saved feedback.

## Follow-up defects

1. **Keep the compact Path/Hide action visible under long status and error feedback.** In the compact view, after a target-diff status or a failed Open/Save error appears, the status/error text consumes the row and the Path/Hide action is no longer rendered visibly. The path field stays open, but the user cannot collapse it from that state. Reserve width for the disclosure control and constrain, truncate, or wrap the status independently. Relevant screenshots: `/tmp/electrocad-ux21-missing-error-min.png`, `/tmp/electrocad-ux21-malformed-error-min.png`, and `/tmp/electrocad-ux21-save-error-b-min.png`.
2. **Keep the compact `Name` label on one line.** At 1000×700 it breaks into `Nam` and `e`, adding avoidable height to the Project panel. Relevant screenshot: `/tmp/electrocad-ux21-initial-min.png`.

The previous action-label wrapping and duplicate Keep editing notice did not recur. Keep P1 #27 open for the two compact-panel defects above.

## Screenshots

- `/tmp/electrocad-ux21-initial-min.png` — initial compact layout.
- `/tmp/electrocad-ux21-path-expanded-min.png` — Path expanded; Save/Open remain one line.
- `/tmp/electrocad-ux21-saved-min.png` — successful compact Save.
- `/tmp/electrocad-ux21-open-confirm-min.png` — dirty compact Open confirmation.
- `/tmp/electrocad-ux21-keep-min.png` — one cancellation notice; unsaved state retained.
- `/tmp/electrocad-ux21-replaced-min.png` — Replace loaded 52 V target.
- `/tmp/electrocad-ux21-missing-error-min.png` and `/tmp/electrocad-ux21-malformed-error-min.png` — failed Open preserves the visible model.
- `/tmp/electrocad-ux21-save-error-a-min.png` and `/tmp/electrocad-ux21-save-error-b-min.png` — subsequent Save error replaces earlier feedback.
- `/tmp/electrocad-ux21-initial-wide.png`, `/tmp/electrocad-ux21-open-confirm-wide.png`, and `/tmp/electrocad-ux21-replaced-wide.png` — wide layout, confirmation, and successful Replace.

## Limits

No native Wayland/Xorg session, screen reader, high-DPI transition, or hardware GPU was available. Project persistence still covers design inputs only, not evolving simulation state or results.
