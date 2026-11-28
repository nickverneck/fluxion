# Workbench UX review — round 3

Date: 2026-11-28. Hands-on check of a fresh X11 instance on a 3840×2160 desktop with i3. I resized the test window directly and captured each layout. i3 outer rectangles include its 4 px border.

## Results

- **Minimum:** 1004×704 outer (about 1000×700 client). Compact header, viewport, run/status row, and all five result cards remained visible. The hierarchy and inspector needed scrolling; six wheel-down steps over the hierarchy exposed all four items and the closed-loop status, and seven over the inspector reached SOC and model assumptions. Panel scrolling left the camera view unchanged. Three wheel-down steps over the viewport zoomed the scene out.
- **1256×756 client:** 1260×760 outer. No title, viewport-control, status, or metric collisions. The summary boundary text wrapped cleanly.
- **1876×1036 client:** 1880×1040 outer. The complete hierarchy, inspector, scene, controls, status, and metrics were visible without scrolling or collisions.
- **Keyboard:** Shift+Tab reached Battery with a visible focus outline; Down selected Outbound wire, changed its inspector values, and highlighted its mesh. Tab reached Fit scene and Reset view; Enter activated each after zooming and restored the expected framing. Tab also reached Run with a visible focus outline.
- **Run/result:** Pointer activation completed one 3600 s run. The UI showed `Complete · 3600 s`, 1.992 A, 47.841 V, 90.04% SOC, 25.33 °C, and −2.976e−8 J. It labels the residual `NO LIMIT` and says the battery + wire stores are the boundary, load and heat leave, and no residual tolerance is configured. No pass/fail claim was shown.

## Remaining work, by priority

1. **Fix and validate keyboard Run activation before claiming it works.** An independent code review found that custom Enter/Space handling can combine with GPUI's synthesized click on key-up and invoke Run twice. I deliberately did not activate Run with Enter/Space; the pointer run above completed once. Recheck exactly-once behavior after the fix.
2. **Verify accessibility through the platform accessibility tree and a native screen reader.** This review confirmed visible focus and keyboard navigation only; it did not validate spoken names, selected state, dynamic Run status, or disabled-state announcements.
3. **Exercise Wayland and GPU error reporting.** Wayland was unavailable here; viewport error display and clearing were not fault-injected.
4. **Check high-DPI scaling and continuous interactive resize transitions.** Tested only these directly set X11 sizes at the desktop's current scale.
5. **Object picking remains unimplemented**, as already disclosed by the prototype.

## Limits

No Wayland session, native screen reader, high-DPI transition, GPU fault injection, or picking was tested. This review validates layout and interaction behavior, not simulation physics. The scene remains labeled illustrative and not to scale.
