# Selected route point context — native Wayland UX review

## Environment

- Reviewed the prototype in Hyprland on native Wayland at 1000 × 700 on isolated workspace 4.
- Opened the V2 70-point route fixture. The outbound route measures approximately 116.483 m.
- Workspace 2 and the user's Chrome session were not touched.

## Results

- **P64:** the inspector showed `(63, 0, 0) m` and no selected-context card. P64 remains in the first 64-row preview, so there is no duplicate context card. See [P64](final-p64.png).
- **P65:** the selected-context card is visible beside the point/route summary and before the editable controls. It shows `(64, 1, 0) m`, Segment 64 (P64 → P65) at approximately 1.41421 m, and Segment 65 (P65 → P66) at approximately 1.41421 m. Labels and SI units are legible at this window size. See [P65 context](final-p65.png).
- **P70:** the card shows `(69, 0, 0) m` and only Segment 69 (P69 → P70), approximately 2.23607 m. The Next button is disabled at the route endpoint. See [P70 context](final-p70.png).
- The header continued to show `SAVED PROJECT`; navigation did not apply or alter geometry.

**Result:** the selected context is discoverable as soon as the geometry section is revealed. P64 avoids duplication, P65 shows both adjacent segments, and the final point shows only its incoming segment.

## Evidence

- [P64, no duplicate context card](final-p64.png)
- [P65, coordinates and two adjacent segments](final-p65.png)
- [P70, endpoint and incoming segment](final-p70.png)
