# Independent evidence review

**Reviewer:** fresh read-only agent review, 2026-12-04
**Scope:** capture hashes/dimensions, visible UI states, protocol-claim limits, and compositor restoration. This was not a second live interaction session.

## Findings

- The PNG hashes match the archived manifest. Logical client sizes 1000×700 and 1256×756 correspond to physical captures 1250×875 and 1570×945 at 1.25 scale.
- `client-observations.txt` records the native Wayland client as `xwayland: false`. Captures show the initialized viewport at both sizes, Load selected at 1000×700, and Outbound wire selected at 1256×756.
- At 1000×700, `orbit-before-1000x700.png` and `orbit-after-1000x700.png` are byte-identical. They do not support a camera-change claim. The separate `orbit-external-before/after-1000x700.png` pair visibly changes the camera while retaining the same project and selection; the report uses that pair.
- The 1256×756 `orbit-before/after` pair shows a changed camera view.
- The protocol log contains fractional-scale traffic but does not reliably associate that traffic with the Workbench's target-size buffers. The report includes the raw trace for audit and does not claim that it proves Workbench protocol negotiation.
- Evidence covers starting at scale 1.25 and resizing the client while that scale remained fixed. A monitor-scale change while the app is running remains unverified.
- The original state is restored: HDMI-A-1 is 3840×2160 at 30 Hz and scale 1; workspace 1 and cursor `(1561, 782)` match their saved baseline.

No evidence-integrity or restoration blocker was found. The report limits its claims to the reviewed captures and observations.
