# P2 #65 — measured magnetic-probe overlay layouts

## Change

The supported-size TestPlatform overlay cases now derive `CanvasBounds` from the painted `viewport-canvas-input` after `show_results` is false and the Viewport has settled. This avoids carrying a stale canvas size from the Results panel. The tests then install those measured window-origin and extent values into Workbench state so camera projection, marker picking, and chip placement use the same logical canvas bounds as the viewport.

The compact and wide TestPlatform canvases measure 600×343 and 710×395 logical px, respectively. A first experiment measured the compact canvas as 600×380.5 while Results was still occupying the center panel; moving measurement after the viewport became visible corrected the layout and the tested projection.

The no-fit/fallback, status-gate/accessibility, marker-relocation, and new true-overlap fixture cases use measured bounds. The older fixed 620×500 unit cases remain only as explicitly labeled synthetic geometry stress tests (`magnetic_probe_overlay_moves_around_terminal_points_and_respects_small_bounds` and `edge_clipped_terminal_marker_is_returned_and_rejects_overlapping_chip_slot`).

## Deterministic overlap reference

[The disposable V5 fixture](native-overlap-fixture-v5.json) has SHA-256 `a5abcce1dbaae28b610edb0b644cc61cb40a94875decde35bac35ecc09512bfc`. It preserves the routed geometry and model and authors only two view-only terminal anchors: BatteryPositive `(-10,+10,0)` m and BatteryNegative `(+10,-10,0)` m. With a fitted +Z view and `CameraState::pan(0,5)`, TestPlatform projects BatteryPositive into the outline of the initial top-left 260×40 px candidate. The status chip then moves to the first safe top-row candidate:

| Window | Canvas origin and size | BatteryPositive center | Initial candidate | Relocation |
| --- | --- | --- | --- | --- |
| 1000×700 | `(177,136.5)`, `600×343` | `(202.6,87.7)` | `(16,90)` | `(256,90)` |
| 1256×756 | `(245,136.5)`, `710×395` | `(242.8,101.0)` | `(16,90)` | `(288,90)` |

The new TestPlatform regression verifies that the marker-free initial candidate is `(16,90)`, the BatteryPositive outline intersects that rectangle, each measured layout selects the exact relocated origin above, and the rendered chip bounds match the computed canvas-relative position. It also verifies view-only invariance. The native tester must still capture this overlap on the desktop and verify real selection/focus, click-through, and Results/energy-ledger invariance.

See the [native critic fixture recipe](p2-65-native-overlap-fixture.md) for setup and evidence instructions.

## Validation

- `cargo +1.97.1 test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support magnetic_probe_panel_layout_tests -- --nocapture`: **10 passed**.
- `cargo +1.97.1 test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support magnetic_probe`: **32 passed**.
- `cargo +1.97.1 fmt --all` passed.
- Strict all-target Clippy with `gpui-test-support` and `-D warnings` passed.
- `cargo +1.97.1 build --manifest-path prototypes/workbench-ui/Cargo.toml --release` passed.
- `git diff --check` passed before the evidence/backlog update.

## Source identity and limits

- `prototypes/workbench-ui/src/main.rs` SHA-256: `b5adbfe6bdf12571574ccb200b1c73b441fb944b88c9c696a19810118ff3e7db`.
- Git blob SHA-1: `135b78cb153d7b07855c55353379fb72d0be013e`.

The measured layout, coordinate table, and fixture are TestPlatform references. Native Hyprland verification of actual marker/card intersection, relocation, click-through, selection/focus, and state invariance remains pending.
