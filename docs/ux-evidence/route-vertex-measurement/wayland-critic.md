# Saved route vertex measurement — native Wayland UX review

## Environment and setup

Reviewed the rebuilt workbench on native Hyprland Wayland (`xwayland=false`) on the 3840×2160, scale-1 output. The floating client was tested at exactly 1000×700 and 1256×756. I opened a disposable copy of the saved 70-point V2 `Route UX review` project under `/tmp`; the repository fixture was not modified and no save or simulation was run.

Selected saved Outbound P1/70 at `(0 m, 0 m, 0 m)`. The UI initially showed target 1. I entered target 70 into the one-based field using keyboard input, then used Tab and Enter to activate Measure. I repeated the valid entry and activation at both client sizes. At 1000×700 I also entered target 71 and used the same keyboard activation to inspect invalid-index feedback.

## Results

The target input and Measure button remain on one row at both sizes. The selected source summary and Inspect local route action stay visible above the measurement controls. The results are clearly labeled as a 3D straight-line chord and a centerline path on the same saved route, and both values include meters.

For Outbound P1 to P70, the UI displayed:

- Chord distance (3D straight line): `6.900000e1 m` (69 m).
- Centerline path distance: `1.164834e2 m` (approximately 116.4834 m).

Both results fit completely inside the compact pinned context at 1000×700, including the status/result border. At 1256×756 the same row and both result labels remain legible, with room for the selected wire properties underneath. At 1000×700, the selection-properties section begins below the result and is partly below the inspector fold; the pinned route summary, action, input, Measure button, and complete result remain visible. I did not scroll the lower properties section during this pass.

Tab moved from the focused target field to Measure, and Enter activated the button at both sizes. The 1000×700 invalid target `71` displayed orange feedback: the target is invalid and the accepted range is 1 to 70. The input remained visible for correction.

## State boundaries and limitations

The project remained marked `SAVED PROJECT`; the source remained `P1/70`, the route length stayed `116.48 m`, the camera framing and route rendering did not change through measurement, the simulation remained in its pre-run state, and result metrics remained blank. Only the target entry and transient measurement feedback changed. The measurement reads saved geometry and does not apply a coordinate draft. No draft was present in this review.

The valid live case covered the saved route endpoints P1→P70. Same-point zero, reverse-order measurement, malformed text, and exact accessibility-tree announcements remain covered by source/unit review rather than this GUI pass. I verified keyboard focus/activation visually; I did not test screen-reader speech. The measurement feature is view-only; the app was run from the disposable fixture directory and was closed without saving.

## Screenshots

- [1000×700 valid P1→P70 measurement](wayland-1000x700-valid-p1-p70.png)
- [1000×700 invalid target 71](wayland-1000x700-invalid-71.png)
- [1256×756 valid P1→P70 measurement](wayland-1256x756-valid-p1-p70.png)
