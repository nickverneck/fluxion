# Independent evidence review

**Date:** 2026-12-04
**Scope:** read-only review of the live native Wayland scale-transition evidence.

## Findings

- All screenshot and metadata hashes verify.
- Captures measure 1250×875, 1500×1050, and 1000×700 at monitor scales 1.25, 1.5, and 1.0.
- Client snapshots identify the same PID (124484), native Wayland (`xwayland: false`), and unchanged `(100,100)`, 1000×700 logical window throughout the scale changes.
- The frames show the viewport rendering after each transition and support the Load/Battery/Load selection claims.
- The report accurately says intermediate frames, 1256×756, camera orbit, and physical input were not tested.
- Monitor mode/scale, workspace 1, and cursor `(1561, 782)` match the pre-test baseline.

The P1 runtime-scale-transition subtask is supported by this evidence. No evidence or restoration blocker was found.
