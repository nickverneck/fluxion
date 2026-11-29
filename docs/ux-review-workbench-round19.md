# Workbench UX review: round 19

## Scope and setup

Reviewed the P1 #26 project-field and compact-sidebar changes from the current worktree. Rebuilt and launched `prototypes/workbench-ui/run.sh` from private scratch directories so project files stayed under `/tmp/electrocad-ux19-run-wide` and `/tmp/electrocad-ux19-run-min`.

The wide pass used Xvfb :121 at 1600×1000. The minimum-layout and interaction pass used Xvfb :123 at 1000×700 with i3 and Mesa software rendering. One earlier Xvfb session exited during input; I restarted once and completed the bounded interaction pass on :123. Xorg still fails because `Xorg.wrap` requires a console session, and this host has no Wayland compositor. These are Xvfb checks, not native compositor, hardware-GPU, or high-DPI validation.

## Results

**Pass at 1000×700: project controls and hierarchy are reachable.** The Path disclosure opens and closes the path field. The scroll cue reads `HIERARCHY · SCROLL FOR MORE`; wheel scrolling reveals Battery, Outbound wire, Return wire, and Load. The compact default shows the Battery row and part of Outbound wire without scrolling.

**Pass at 1000×700: Save and Open buttons activate.** Save wrote a 957-byte V1 JSON file into the scratch directory and changed the status to Saved. The Open button loaded a separately prepared `open.json`; the name changed to `Round 19 target`, the Battery summary showed 52 V, and status reported that the next run starts at t = 0 s.

**Pass: dirty replacement displays the selected path and preserves the design on Keep editing.** With unsaved edits, Open expanded the Path field and showed `open.json` above the confirmation. Replace loaded the prepared 52 V project. Keep editing retained the edited project and displayed cancellation feedback. The feedback currently appears twice; see defects below.

**Pass: project fields support pointer and keyboard editing.** Clicking within the name inserted a character at that position. Home/End insertion was saved and verified in the project JSON. Shift+Right showed a visible selection; Ctrl+A selected the full path; Ctrl+C followed by End/Ctrl+V duplicated the selected name text. Ctrl+X removed the selected name, and Ctrl+V restored it. Saving confirmed the resulting name in JSON. In the path field, clicking and inserting at the caret, Home insertion, Ctrl+A replacement, and restoring `open.json` all worked.

**Pass: AltGr text entry on the Linux X11 key path.** With the Xvfb keyboard set to German layout, AltGr+Q inserted `@` into the project name. Saving confirmed the character in the JSON file.

**Pass at 1600×1000: wide project panel.** The initial wide screenshot shows the Name and File path fields, Save/Open controls, and the hierarchy without the compact label wrapping seen at 1000×700.

**Defect: compact action labels wrap into multiple lines.** At 1000×700, `Path…`, `Hide path`, `Open`, `Replace`, and `Keep editing` break across lines in narrow buttons (for example, `Open` appears as `Ope`/`n`). The actions remain clickable, but their labels are awkward and harder to scan. Keep accessible names while giving these actions legible compact labels or more width.

**Defect: Keep editing renders the cancellation notice twice.** After dismissing the confirmation, `Open canceled · current design preserved` appears twice in the project panel. This consumes sidebar space and reads like duplicate feedback.

## Follow-up tasks

1. Fix compact Project action layout so Path/Hide path, Save/Open, and Replace/Keep editing remain legible at 1000×700, with accessible names preserved.
2. Render the Keep editing cancellation feedback once while retaining the Unsaved changes state.
3. Recheck the corrected minimum-size layout and the dirty-open flow at both 1000×700 and 1600×1000.

## Screenshots

Temporary evidence is under `/tmp`:

- `/tmp/electrocad-ux19-initial-wide.png` — wide workbench at 1600×1000.
- `/tmp/electrocad-ux19-initial-min.png` — compact project panel before opening the path.
- `/tmp/electrocad-ux19-path-expanded-min.png` — path disclosure and Save/Open controls.
- `/tmp/electrocad-ux19-saved-min.png` — Save result at the minimum size.
- `/tmp/electrocad-ux19-ctrl-a-selection-min.png` — visible Ctrl+A selection in the path field.
- `/tmp/electrocad-ux19-dirty-open-min.png` — dirty replacement confirmation with `open.json` visible.
- `/tmp/electrocad-ux19-opened-min.png` — successful Replace, loaded project name and 52 V summary.
- `/tmp/electrocad-ux19-click-caret-min.png` and `/tmp/electrocad-ux19-path-home-x-min.png` — name and path caret insertion.
- `/tmp/electrocad-ux19-shift-selection-min.png` — visible Shift+Right selection.
- `/tmp/electrocad-ux19-copy-paste-name-min.png` and `/tmp/electrocad-ux19-cut-min.png` — clipboard copy/paste and cut behavior.
- `/tmp/electrocad-ux19-keep-feedback-min.png` — duplicate Keep editing notice.
- `/tmp/electrocad-ux19-open-button-min.png` — direct Open button activation.
- `/tmp/electrocad-ux19-scrolled-min.png` — all four hierarchy entities after scrolling.

## Limits

No native Wayland/Xorg session, hardware GPU, high-DPI transition, or screen reader was available. IME composition and drag selection remain outside this custom editor's implemented behavior. The Xvfb software-rendered checks do not establish hardware rendering or native compositor behavior.
