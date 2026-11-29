# Workbench UX review: round 16

## Scope and setup

Reviewed the battery nominal-voltage and terminal-cutoff editors in the current worktree. Built the current source with Rust 1.97.1 and launched it in managed i3 on Xvfb `:116` using the software rendering path. The X server root was 1600×1000. The app was reviewed at a **1000×700 client area** and resized to a **1256×756 client area**. This checks presentation and interaction, not GPU performance or native compositor integration.

The first launch used an existing stale executable; I discarded those captures, rebuilt the app, restarted the Xvfb session, and based this report on the rebuilt binary only. The rebuilt session remained stable through the review.

## Results

**Pass at 1000×700: labels, units, and value presentation.** Selecting Battery showed the voltage-neutral editing summary, and the property editor displayed `Nominal voltage` and `Voltage cutoff`, each with `V` beside its input and Apply button. Capacity and internal resistance remain editable controls. The static summary shows SOC cutoff only; nominal voltage and voltage cutoff do not appear a second time as read-only rows.

**Pass: keyboard Apply updates nominal voltage and project labels.** With the Nominal voltage input focused, Ctrl+A, `52`, then Enter applied the value. The input showed `52 V`, the project name and Battery hierarchy subtitle changed to `52 V`, and status read `Battery nominal voltage updated · next run starts at t = 0 s`.

**Pass: valid cutoff edit and invalid candidate feedback.** With nominal voltage at 52 V, entering `50` in Voltage cutoff and pressing Enter applied it and updated status. Entering `52` as the cutoff and pressing Enter displayed the model validation error `battery cutoff voltage must be below nominal voltage`. The battery remained identified as 52 V.

**Pass: invalid edit preserves an existing result.** After the invalid 52 V cutoff draft, Run 1 hour completed under the previously accepted 50 V cutoff. The result view showed 3,600 reports through 3,600 s, run identity `RUN #1`, and the invalid-editor message remained visible. This confirms the rejected edit did not clear that visible run snapshot. The invalid draft remains in the input until changed; the accepted 50 V value is not shown separately while the draft is invalid.

**Pass: valid cutoff update invalidates stale results and affects simulation.** Changing the cutoff to 51.9 V cleared the previous results, restored the viewport, and removed the current run identity while keeping the run counter available. The next one-hour request produced `RUN #2` and stopped at the battery voltage cutoff at t = 0 s, with the event reporting terminal voltage 51.82739486137307 V. This is an immediate cutoff case; this pass did not validate a later-in-time cutoff crossing.

**Pass at 1256×756: values and selection survive view changes.** Switching from Battery to Outbound wire and back restored the Battery selection, 52 V hierarchy subtitle, and voltage editor values. The project title remained `52 V discharge bench` in the wide header and project panel.

## Layout and discoverability

The inspector scrolls with the mouse wheel at both tested window sizes. At 1000×700, the voltage inputs sit below the initial parameter rows and require scrolling. At 1256×756, the inspector top shows SOC cutoff, capacity, internal resistance, and nominal voltage; the voltage-cutoff field remains below the visible fold. The fields have visible labels and units after scrolling. No defect was observed, though a small persistent scroll cue or a compact grouped battery editor could make the additional controls easier to discover without scrolling.

## Screenshots

Temporary direct-window evidence is under `/tmp`:

- `/tmp/electrocad-ux16-initial-1000x700.png` — rebuilt app at 1000×700 with Battery selected.
- `/tmp/electrocad-ux16-battery-editor-1000x700.png` — scrolled editor with nominal voltage and cutoff inputs, V units, and separate Apply buttons.
- `/tmp/electrocad-ux16-nominal-52-1000x700.png` — nominal voltage applied as 52 V; project and hierarchy labels update and status reports t=0 restart.
- `/tmp/electrocad-ux16-cutoff-50-1000x700.png` — valid 50 V cutoff applied.
- `/tmp/electrocad-ux16-run-with-invalid-draft-1000x700.png` — invalid 52 V cutoff feedback while RUN #1 and its 3,600-report snapshot remain visible.
- `/tmp/electrocad-ux16-cutoff-51_9-clears-results-1000x700.png` — valid cutoff edit clears the prior snapshot and resets the visible run identity.
- `/tmp/electrocad-ux16-terminal-cutoff-run2-1000x700.png` — RUN #2 stopped at the changed cutoff at t=0 s.
- `/tmp/electrocad-ux16-wide-top-1256x756.png` — wide layout with the top of the scrollable Battery inspector.
- `/tmp/electrocad-ux16-outbound-selection-wide.png` and `/tmp/electrocad-ux16-battery-selection-restored-wide.png` — selection away and back, with Battery values preserved.

## Limits and follow-up

This pass did not use native Wayland, native Xorg, high-DPI scaling, a screen reader, or a hardware GPU. It did not test a cutoff reached after a nonzero elapsed time, battery parameter edits during an active worker, or a no-op edit against a completed run. Those cases remain covered or open according to the code review and automated tests; this report makes no live claim for them. Keep platform and accessibility checks under P1 #11 and the remaining property-editor work under P1 #6.
