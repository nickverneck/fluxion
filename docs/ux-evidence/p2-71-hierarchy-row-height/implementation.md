# P2 #71 — Compact hierarchy row visibility

## Change

The narrow Design sidebar no longer reserves an empty 24 px Library-copy feedback slot. Its outer vertical gaps shrink from 6 px to 3 px below 1180 px width, and the hierarchy header uses a 2 px internal gap. These compact-only changes preserve the expanded project path and create room for a complete component row. The 1256 px layout keeps its existing outer gaps.

The compact keyboard hint is a single line, `Tab ↑↓ Enter Space`. Its accessible Note label retains the full instruction: Tab moves between controls, Up and Down move through hierarchy items, and Enter or Space selects the focused item. The project path can still be hidden and restored with its existing Path control; the test confirms the saved path string survives that transition.

The hierarchy scroll-control step is now 60 px. The loaded-project TestPlatform layout measured the Outbound, Return, and Load rows at a 60 px pitch; Battery is taller at 62 px because of its two-line detail. A 60 px step aligns the regular rows, and the existing maximum-offset clamp leaves the last row reachable.

## Test coverage

`loaded_project_hierarchy_rows_fit_above_the_banner_at_compact_and_wide_sizes` opens a real temporary project file with the full path field expanded at 1000×700 and 1256×756. It installs a retained result snapshot, moves selection through Battery, Outbound, Return, and Load with keyboard navigation, and uses the actual hierarchy Down control to scroll each row into view. It checks each row fits the measured Design scroll viewport and ends above the fixed fidelity banner. It also checks selection, focus, project revision/path/model, camera, and retained run state, and verifies compact path hide/show preserves the path.

At 1000×700, TestPlatform measured a 76.5 px Design hierarchy viewport, a 62 px Battery row, and 60 px Outbound/Return/Load rows. The compact keyboard hint measured 19.5 px high, one line. The test checks complete row bounds at both requested window sizes. The TestPlatform harness did not run the scheduled `ScrollAnchor` next-frame callback during arrow-key reveal, so bounds are asserted after activating the real Down control; keyboard focus/selection and state invariants are checked separately. A native Wayland retest remains pending.

## Validation

- `cargo fmt` — passed.
- `cargo fmt --check` — passed.
- `cargo test --features gpui-test-support loaded_project_hierarchy_rows_fit_above_the_banner_at_compact_and_wide_sizes -- --nocapture` — passed, 1 test.
- `cargo test --features gpui-test-support` — passed, 460 tests, 0 failures (77.68 s).
- `cargo clippy --all-targets --all-features -- -D warnings` — passed.
- `cargo build --release` — passed.
- `git diff --check` — passed.

## Source identity and remaining review

SHA-256 of `prototypes/workbench-ui/src/main.rs` after validation:

```text
ae754c81364946ad1424db2ee1900ccb1931190363a8fb77d4beae8832f1516a
```

Independent source review approved the frozen source hash `ae754c81364946ad1424db2ee1900ccb1931190363a8fb77d4beae8832f1516a`; its independent focused TestPlatform rerun passed (1/1). Fresh native Wayland review approved at 1000×700 and 1256×756. It verified all four roles through keyboard and scroll controls, full path access and hide/show, unchanged results/ledger and camera, and successful desktop restoration. The 108-entry native evidence manifest verifies from the repository root. See [native review](native-review/report.md) and [checksums](native-review/SHA256SUMS).
