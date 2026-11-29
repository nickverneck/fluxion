# Workbench UX review: round 14

## Scope and setup

Reviewed the material radio arrow-key fix from the current worktree. Built the workbench with Rust 1.97.1, then ran it under managed i3 on Xvfb `:109` with software rendering. i3 reported an exact **1000×700 client area** (1004×720 outer window). Mesa reported that DRI3 was unavailable. This pass validates UI interaction and presentation, not rendering performance.

The app and managed session stayed available through the 1000×700 interaction. Xvfb/i3 exited during capture cleanup: one wraparound screenshot is black and is not evidence. The 1256×756 resize was not captured, so wide-size arrow behavior is not claimed as live-tested in this round. Earlier rounds 11–13 checked the wire editor at 1256×756.

## Results

**Pass at 1000×700: arrow movement, focus, and selected state stay together.** Selected the Outbound wire and scrolled the inspector to its Copper/Aluminum choices. Starting from Copper, Right selected Aluminum and moved the visible teal focus outline to Aluminum. The hierarchy changed from `Cu · AWG 12 · 2.00 m` to `Al · AWG 12 · 2.00 m`; the simulation status reported `Outbound wire updated · next run starts at t = 0 s`. Left returned to Copper with the focus outline, hierarchy, and status synchronized. Right and Left were repeated to check both wraparound directions; each key moved to the other choice and all visible state stayed aligned.

**Existing keyboard activation remained covered.** Round 13 had already exercised Tab followed by Space on the material choice and Enter on the AWG/length Apply fields. The new arrow handler is limited to horizontal arrows; this review did not repeat the Enter/Space path.

**Rejected material candidate path.** The visible editor has no control that makes a Copper↔Aluminum selection invalid while leaving the selected wire otherwise valid. I did not fabricate an invalid UI state. The independent code review checked that a rejected edit does not move focus.

## Screenshots

Temporary evidence under `/tmp`:

- `/tmp/electrocad-ux14-wire1000-selected.png` — selected Outbound wire at 1000×700.
- `/tmp/electrocad-ux14-wire1000-editor.png` — scrolled material, AWG, and length controls.
- `/tmp/electrocad-ux14-radio-after-right-1000.png` — Right selects Aluminum and moves the focus outline; hierarchy and status update.

The repeated arrow sequence was observed live, but the black wraparound capture is intentionally omitted from the evidence list. Do not use it to infer that a UI state was visible.

## Limits and follow-up

The 1256×756 resize was not completed because the Xvfb/i3 processes exited before the resize command. One wraparound screenshot was black during session teardown; the live sequence itself had shown the control change, but that capture cannot substantiate it. This round did not test native Wayland, high-DPI scaling, a screen reader, or GPU pacing. Native Xorg/Wayland was unavailable from the current TTY. Keep those platform/accessibility checks open under P1 #11. No additional interaction defect was observed at the tested 1000×700 size.
