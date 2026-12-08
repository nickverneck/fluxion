# Manual XYZ zero-distance caveat: compact layout fix

## Finding addressed

The initial native Wayland report remains at [`wayland-review/report.md`](wayland-review/report.md) with its original captures. At 1000×700, measuring `(0, 0, 0) m` showed `0 m` while the contact/connectivity caveat fell below the clipped Properties viewport. The initial report also verified that the full accessible description contained the warning.

## Change

The measured manual-XYZ result uses a compact value-and-warning layout. It omits a redundant visible heading, shows the 3D separation value, and places `Distance can't prove contact/connectivity.` immediately below it. This wording applies to both zero and nonzero measurements. The manual card uses 11 px text with no vertical padding or inter-row gap so both rows fit the compact viewport. Same-route, cross-route, invalid, and unavailable result layouts are unchanged.

The status keeps its full accessible label and description. That description retains the exact full-precision separation and target coordinates, identifies the point as temporary and view-only/not saved as project geometry, and says that zero distance does not imply physical contact or electrical connectivity. The visual shorthand does not change target-mode semantics or the saved model.

## Regression coverage

`zero_distance_manual_caveat_and_value_fit_initial_measurement_viewport` exercises the actual Measure button with a zero-distance XYZ target at 1000×700 and 1256×756. It verifies that the value and caveat rows both fit within the Properties scroll viewport after the action's reveal, checks the complete accessible explanation, and compares project revision/geometry, route selection/source point, camera, visible run ID, run counter/status, energy ledger, report count, and immutable plot data before and after measurement.

TestPlatform does not run the nested next-frame callback used by the native button reveal, so the regression explicitly invokes the same result reveal helper before checking the final viewport bounds. The initial native critic's finding remains open for fresh Wayland confirmation.

## Validation

- Focused compact/wide regression: **1 passed**.
- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support`: **435 passed, 0 failed**.
- `cargo clippy --manifest-path prototypes/workbench-ui/Cargo.toml --all-targets --features gpui-test-support -- -D warnings`: passed.
- `cargo check --manifest-path prototypes/workbench-ui/Cargo.toml`: passed.
- `cargo build --manifest-path prototypes/workbench-ui/Cargo.toml`: passed.
- `cargo fmt --all -- --check`: passed.
- `git diff --check`: passed.

## Review status

The fresh [source review](compact-caveat-fix-source-review.md) approved this presentation change. A fresh native Hyprland [retest](wayland-fix-review/report.md) confirms the value and warning are visible together without scrolling at 1000×700 and 1256×756; backlog P2 #67 is complete.
