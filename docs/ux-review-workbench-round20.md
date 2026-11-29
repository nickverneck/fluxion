# Workbench UX review: round 20

## Scope and setup

Reviewed the P1 #27 compact Project action changes from the current worktree. Rebuilt the prototype in an isolated target directory with Rust 1.97.1. The first build hit a rustc/LLVM SIGSEGV while compiling `wayland-sys`; retrying with `RUST_MIN_STACK=16777216` and two build jobs succeeded. Ran the rebuilt app with Xvfb+i3 and Mesa software rendering at 1000×700 and 1600×1000. A later compact relaunch used `/tmp/electrocad-ux20-run-min`; no project file was saved during this review.

Xorg still requires a console session on this host, and no Wayland compositor is available. These checks do not establish native Wayland/Xorg, hardware-GPU, or high-DPI behavior.

## Results

**Pass at 1000×700: compact Save/Open labels fit on one line.** The initial compact screenshot shows both buttons fully visible and the `Path` disclosure on one line without clipping. The project `Name` field label itself wraps as `Nam`/`e`, which is separate from the action-label fix.

**Compact Path activation needs retesting.** Clicking the visible `Path` button twice produced a focus outline but did not reveal the path field in this session. The keyboard text injection used for the project fields also produced malformed repeated characters; I did not use that state to judge saving or replacement. The app process later ended with status 143, so I relaunched it for click-only checks. This does not establish whether the disclosure defect is in the app or the input harness.

**Pass at 1600×1000: Save/Open are one line and the target path remains visible during confirmation.** The expanded path field showed the entered relative path `electrocad.json`. Clicking Open from the initial unsaved state displayed the replacement confirmation while that path remained visible immediately above it. Its resolved absolute location was not displayed.

**Pass: Keep editing dismisses the confirmation once and preserves the unsaved state.** Clicking Keep editing once closed the confirmation; `UNSAVED CHANGES` remained in the header and `Open canceled · current design preserved` appeared once.

The compact Replace/Keep labels were not rendered during this review because compact Path could not be opened and a dirty confirmation was not reached there. Save completion, Replace completion, and an error after a later failed Save were not verified. The wide dirty-open flow reached the confirmation but did not replace a file.

## Follow-up

1. Recheck compact Path activation with a reliable input path, then inspect the compact Replace/Keep labels during a dirty-open confirmation.
2. In a scratch working directory, exercise Save, Open, Replace, and a failed Save followed by another failed Save; verify transient error feedback still appears.
3. P1 #11 follow-up: project actions retain the Button accessibility role while worker-locked, but their click/focus handlers are omitted without an explicit disabled accessibility state. Screen-reader behavior remains unverified; expose an appropriate disabled state if the pinned GPUI/accessibility API supports it.

## Screenshots

- `/tmp/electrocad-ux20-initial-min.png` — 1000×700 compact Project panel; Save/Open and Path labels fit.
- `/tmp/electrocad-ux20-path-click-no-change-min.png` — compact Path click attempt; the control has focus, but the field remains collapsed.
- `/tmp/electrocad-ux20-initial-wide.png` — 1600×1000 workbench with expanded path, Save, and Open.
- `/tmp/electrocad-ux20-dirty-open-wide.png` — dirty replacement confirmation with `electrocad.json` visible.
- `/tmp/electrocad-ux20-keep-feedback-wide.png` — one cancellation notice while `UNSAVED CHANGES` remains.

## Limits

The project text-entry harness was unreliable in this Xvfb session, and several file operations therefore remain unverified. No native compositor, screen reader, hardware GPU, high-DPI, or IME test was performed.
