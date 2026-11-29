# Workbench UX review: round 11

## Scope and setup

Built the current prototype with Rust 1.97.1 and ran it under managed i3 on Xvfb `:103` (1600×1000×24). The app client area was verified as exactly 1000×700, then resized to 1256×756. This was an X11 virtual display with software rendering; it was not a native Wayland or high-DPI test. Native `startx` is unavailable from this TTY because `Xorg.wrap` only permits console users.

## Results

**Pass: Battery inspector at both sizes.** The initial 1000×700 view shows battery summary parameters and the message that capacity/internal resistance are editable. The input rows are farther down the inspector and require scrolling; at 1256×756, both edit fields, units, Apply buttons, and the model-assumptions block fit in the visible panel after scrolling. No controls or status text were clipped at either client size.

**Pass: labels, units, and model limits.** Capacity is labeled in Ah and internal resistance in Ω. The assumptions copy identifies a flat-OCV battery equivalent circuit and says it has no electrochemical or battery thermal state. Material-profile caveats remain visible below the model assumptions.

**Pass: invalid and unchanged edits.** Applying 0 Ah showed the inline message “Battery capacity must be finite and greater than zero,” retained the original 20 Ah design, and did not create a run. After a completed result, applying the existing 0.8 Ω value kept Run #4, the result snapshot, and its status visible.

**Pass: changed values clear stale results and restart at zero.** A baseline Single Step produced Run #1 at t=1 s (1.992 A, 47.841 V). Changing capacity from 20 Ah to 10 Ah cleared the snapshot, removed the visible run identity, and showed “Battery capacity updated · next run starts at t = 0 s.” The next Single Step produced Run #2 at t=1 s. A subsequent one-hour run completed as Run #3 at t=3600 s with 80.08% SOC.

Changing internal resistance from 0.08 Ω to 0.8 Ω cleared the previous result and showed the same restart status. The next Single Step was Run #4 at t=1 s, with 1.934 A and 46.453 V. This confirms the changed battery parameters feed the simulation output. Keyboard entry into the resistance field and Tab→Enter activation of Apply were exercised.

**Pass: active-worker lock.** Run Until 100,000 s displayed an asynchronous-running status; while active, both battery input fields and Apply buttons were disabled. The run reached the configured SOC cutoff at about 17,685.160 s before the cancellation event was delivered; the final status retained the cutoff detail. This review did not rely on the run completing the full 100,000 s target.

## Follow-up

The same Capacity and Internal resistance values appear first as read-only summary rows, then as editable controls lower in the scrollable inspector. The Battery header says those properties are editable, so the repeat is not blocking, but at 1000×700 the user must scroll past the summary values to reach the inputs. A compact edit section that replaces the duplicate rows, or an explicit cue to scroll to the edit controls, would make the workflow clearer. This verified improvement is tracked as P2 #11 in [the backlog](backlog.md).

## Screenshots

Disposable local screenshots under `/tmp`:

- Fresh Battery inspector at 1000×700: `/tmp/electrocad-ux11-initial-1000x700.png`
- Battery fields and model assumptions after scrolling: `/tmp/electrocad-ux11-battery-editor-near-top.png`
- Invalid capacity feedback: `/tmp/electrocad-ux11-capacity-invalid.png`
- Changed capacity and stale-result clearing: `/tmp/electrocad-ux11-capacity-updated.png`
- One-hour 10 Ah result: `/tmp/electrocad-ux11-capacity-one-hour.png`
- Changed resistance result at t=1 s: `/tmp/electrocad-ux11-resistance-next-run.png`
- Active-worker disabled battery controls: `/tmp/electrocad-ux11-active-worker.png`
- Battery inspector and results at 1256×756: `/tmp/electrocad-ux11-battery-wide-1256x756.png`
- Unchanged resistance preserving Run #4 result: `/tmp/electrocad-ux11-wide-noop.png`
