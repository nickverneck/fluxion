# Route measurement result reveal

Date: 2026-12-05  
Finding: [Round 44 native UX critique](../fresh-workbench-ux-critic-round44/report.md)

## Change

The measurement result's scroll target previously used only the chord row's painted bounds. The result card is rendered as three children: a heading, the 3D chord distance, and the centerline path distance. When the user measured Outbound P1→P70 at 1000×700, the chord could be revealed while the path row remained below the Properties viewport.

The prepaint callback now unions the heading through the last result row and stores that complete content extent as the reveal target. This preserves the existing deferred post-paint reveal used by mouse and keyboard activation. The Measure button also has a debug selector so TestPlatform can activate the real control.

## Validation

- `cargo +1.97.1 fmt --manifest-path prototypes/workbench-ui/Cargo.toml -- --check` — passed.
- `CARGO_TARGET_DIR=target/workbench-ui cargo +1.97.1 test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support --quiet` — 319 passed, 0 failed.
- Focused actual-Measure-action test at 1000×700 and 1256×756 — passed. It confirms P1→P70 output, retained Measure focus, and unchanged project revision/geometry, selected route/point, camera, run ID/counter/status, ledger, report count, and immutable plot data.
- Focused full-card reveal-target test at 1000 px height and widths 1000/1256 — passed. After activating Measure and applying the painted scroll target, the complete result card, heading, chord row, and centerline row fit inside Properties.
- Existing `route_measurement_and_coordinate_editor_stay_reachable_at_compact_and_wide_sizes` regression — passed.
- `CARGO_TARGET_DIR=target/workbench-ui cargo +1.97.1 clippy --manifest-path prototypes/workbench-ui/Cargo.toml --all-targets --features gpui-test-support --quiet -- -D warnings` — passed.
- Debug build — passed.
- Release build — passed.
- `git diff --check` — passed.

## Test scope and remaining check

TestPlatform does not run GPUI's nested `cx.on_next_frame` callback. At the target-size synthetic layout, its Properties viewport is 100 px tall while the wrapped result card measures 154.5 px, so that harness cannot prove the card fits at 1000×700 or 1256×756. The target-size UI test exercises the actual Measure button and verifies focus and design/run-state preservation; the tall-window test verifies the full unioned reveal bounds. A native Wayland retest at both target sizes is still required to verify that the deferred automatic reveal brings the whole result card into view after a real Measure activation.

This is a presentation and scrolling change only. It does not alter route geometry, measurement math, or simulation state.
