# Independent UX evidence review

**Date:** 2026-12-04
**Scope:** read-only review of the fresh 1.25-scale Workbench walkthrough, captures, hashes, and compositor restoration. No second live interaction session.

## Findings

- All 24 screenshot hashes verified. Captures are 1250×875 for 1000×700 logical and 1570×945 for 1256×756 logical.
- Representative frames support the report's Library-overflow, selection, Properties scrolling, and camera-orbit claims. Both before/after orbit pairs have distinct hashes.
- HDMI-A-1 is restored to 3840×2160 at 30 Hz, scale 1; workspace 1 and cursor `(1561, 782)` match the saved baseline.
- Keep Library overflow cue and reachability work nested under P2 #8. Suggested acceptance: show a clear overflow cue or keyboard reveal path, then verify that the final card is reachable at both sizes without changing selection or camera.

The critic did not establish that wheel scrolling fails: physical input was unavailable and Hyprland rejected its synthetic `mouse:5` attempt. Wheel/trackpad delivery therefore remains an open validation item, not a reproduced defect.
