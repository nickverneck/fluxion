# Magnetic probe status layout: source review

**Date:** 2026-12-05  
**Verdict:** Pass for the source-level P2 #36 spacing fix. No source-layout blocker found. Native Wayland confirmation remains outstanding, so P2 #36 and P3 #10 should stay open until the separate native retest.

## Layout audit

The magnetic-probe card is anchored at viewport-local `top=90` and `left=16`, with a 360 px maximum width ([main.rs:18463-18472](../../../prototypes/workbench-ui/src/main.rs:18463)). The route badge is at `top=12`, `left=12`; at the two target widths it wraps to three lines at compact and two at wide ([main.rs:18511-18541](../../../prototypes/workbench-ui/src/main.rs:18511)). The TestPlatform measurements recorded in the [implementation note](status-badge-layout-fix.md) give:

| Window | Status bounds `(x, y, w, h)` | Route badge bounds `(x, y, w, h)` | Vertical gap |
|---|---:|---:|---:|
| 1000×700 | `(193, 226.5, 360, 68.5)` | `(189, 148.5, 412, 68.5)` | `9.5 px` |
| 1256×756 | `(261, 226.5, 360, 68.5)` | `(257, 148.5, 500, 49)` | `29 px` |

These bounds clear the badge at both sizes; their horizontal spans overlap, so the vertical gap is the relevant measure. The focused regression re-run below passed its `>=8 px` assertion at both sizes. The exact coordinates are documented measurements; the test itself asserts the gap and only prints bounds on failure.

Ready and no-glyph states use the same card layout. The ready heading is `OBSERVATION POINT · B DIRECTION`; the other states use `MAGNETIC PROBE · NO GLYPH`. All statuses share the same AccessKit `Status` role and a status-specific accessible name ([main.rs:18479-18496](../../../prototypes/workbench-ui/src/main.rs:18479)); non-ready statuses map to no glyph ([main.rs:1103-1115](../../../prototypes/workbench-ui/src/main.rs:1103)). The no-glyph copy can wrap differently, but its top and width constraints are unchanged. The TestPlatform case confirms the `directions-required`, singular `sample-error`, and `invalid-probe` cards are present, produce no glyph, and preserve the state snapshot ([main.rs:27191-27232](../../../prototypes/workbench-ui/src/main.rs:27191), [main.rs:27391-27418](../../../prototypes/workbench-ui/src/main.rs:27391)). It does not record those cards' exact bounds or separately assert their badge gap.

The camera controls are anchored at viewport-local top/right 12 px ([main.rs:18565-18573](../../../prototypes/workbench-ui/src/main.rs:18565)). The ready-state regression computes rectangle intersection and verifies no overlap at both sizes ([main.rs:27356-27375](../../../prototypes/workbench-ui/src/main.rs:27356)). The no-glyph cases reuse the exact same card anchor, so their top edge remains below the controls' top area.

The metric reference scale is anchored left/bottom 16 px ([main.rs:18013-18042](../../../prototypes/workbench-ui/src/main.rs:18013)); the status starts 90 px below the viewport top. This leaves the scale at the opposite corner with substantial vertical separation at 700 px and 756 px window heights. The layout regression does not capture metric-scale bounds or assert non-overlap with it, so this conclusion is based on the fixed opposing anchors and requested viewport sizes rather than a dedicated bounds assertion.

The status card has no `.occlude()` call or pointer handler ([main.rs:18463-18503](../../../prototypes/workbench-ui/src/main.rs:18463)). Viewport picking still requires the transparent viewport hitbox to be hovered at release ([main.rs:4568-4569](../../../prototypes/workbench-ui/src/main.rs:4568), [main.rs:18313-18316](../../../prototypes/workbench-ui/src/main.rs:18313)). This supports the intended pass-through behavior in source. The earlier native review clicked through the old card position, which still lies inside the moved card at the test sizes ([Wayland report:34](wayland-critic/report.md)); it does not replace the requested post-fix native picking check.

## Test strength and remaining evidence

`viewport_magnetic_probe_gate_is_accessible_and_view_only` checks the ready card's badge gap and separation from camera controls, and checks ready accessible copy when TestPlatform supplies an accessibility tree ([main.rs:27343-27389](../../../prototypes/workbench-ui/src/main.rs:27343)). It also checks visible no-glyph cards and unchanged project/model/run/report/ledger/sample/selection/camera state. The accessibility-tree assertion is conditional, and the no-glyph cases do not assert accessible names. TestPlatform does not render the wgpu viewport; the test cannot establish native text appearance, actual route picking through the relocated card, or screen-reader output.

The spacing implementation otherwise has a direct relationship to the finding: the heading was obscured by the route badge, and increasing the card's viewport-local top offset moves the full card below the badge without moving the badge or controls. The source and headless geometry evidence are adequate for this code change. The separate native Wayland pass must still confirm the heading is visibly clear at both sizes and that route picking works through the moved card before the backlog item is closed.

## Validation

- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support viewport_magnetic_probe_gate_is_accessible_and_view_only -- --nocapture`: **1 passed**.
- `git diff --check`: **passed**.
- This review added this evidence file only; it did not edit source or backlog and did not commit or push.
