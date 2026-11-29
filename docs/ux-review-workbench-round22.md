# Workbench UX review: round 22

## Scope and setup

Fresh task-based visual and interaction review of the compact Project-panel layout fix. Rebuilt with Rust 1.97.1 and ran the prototype at 1000×700 under Xvfb using software rendering. The wide pass used Xvfb+i3 at an exact 1600×1000 client size. Xorg still rejects this shell because it is not a console user, and no Wayland compositor is available; this review does not establish native compositor, hardware-GPU, high-DPI, or screen-reader behavior.

## Results

**Pass at 1000×700: compact labels and actions fit.** The Name and Path field labels each stay on one line. Save/Open and Path/Hide are single-line controls. The Path button expanded the path input and changed to Hide.

**Pass: target-diff state keeps Path/Hide visible.** After saving `/tmp/ec22.json` and changing the target to `/tmp/diff.json`, the status row showed `Different` alongside Hide without clipping or overlap.

**Pass: Open errors keep the status row and Path/Hide usable.** Opening `/tmp/diff.json` showed the missing-file message below the status row. Hide collapsed the path field while the error remained, leaving a visible Path button; clicking Path reopened the field.

**Pass: Save errors keep the status row and Path/Hide usable.** Saving to `/no-such-ux22/foo.json` showed the temporary-file write error on multiple lines below `Different` and Hide. Hide collapsed the field while preserving the error and the Path button. A successful compact Save earlier in the same session created `/tmp/ec22.json` as a 957-byte schema-v1 project. Round 21 independently exercised valid compact Open/Replace; this round exercised the compact Open error path.

**Pass at 1600×1000: initial wide layout.** With i3 managing the Xvfb screen, the workbench filled the 1600×1000 client area. The project fields, Save/Open controls, full hierarchy, viewport, and inspector were visible without clipping. The wide labels remained `Name` and `File path`.

No new UX defect was found in this scope. Mark P1 #27 complete. The worker-locked accessibility state remains tracked under P1 #11.

## Screenshots

- `/tmp/electrocad-ux22-initial-min.png` — compact initial layout, one-line Name label, Saved-state row, Path button.
- `/tmp/electrocad-ux22-path-open.png` — compact Path expansion and Hide control.
- `/tmp/electrocad-ux22-saved.png` — successful compact Save and `Saved` state.
- `/tmp/electrocad-ux22-different.png` — target-diff state with Different and Hide.
- `/tmp/electrocad-ux22-open-error.png` — missing Open error with status and Hide still visible (the crop `/tmp/electrocad-ux22-open-error-crop.png` enlarges the row).
- `/tmp/electrocad-ux22-hide-after-open-error.png` — collapsed path while the Open error remains.
- `/tmp/electrocad-ux22-save-error.png` — multi-line Save error with Different and Hide still visible.
- `/tmp/electrocad-ux22-hide-after-save-error.png` — collapsed path while the Save error remains.
- `/tmp/electrocad-ux22-initial-wide-1600-i3.png` — initial 1600×1000 wide layout under i3.

## Limits

The wide screenshot uses Xvfb/i3 and software Vulkan; it does not validate a physical display or native Wayland/Xorg session. No new physics behavior was tested.
