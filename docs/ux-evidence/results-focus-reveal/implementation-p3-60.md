# P3 #60 implementation

- Source: `prototypes/workbench-ui/src/main.rs`
- SHA-256: `f1a0fde5e916bd848c9905fceb9c4c4488e4aef39b0a8bdba79e500b1e4d488d`
- Status: implementation, TestPlatform validation, independent source review, and native Wayland review complete.

The compact Results help paragraph explaining the `Y*` range was below the chart details and appeared as a clipped fragment when the density chart group was focused. It now appears before the chart row, where it is fully visible at the initial Results scroll position at 1000×700 and 1256×756. The rule is 5% of the data span for varying data; for near-constant data, it is 5% of the largest of 1 unit and the absolute data minimum and maximum. The source SHA recorded above predates the wording clarification in P3 #61; the original caption and detail copy described this as a maximum magnitude “floored at 1 unit,” which could be read as flooring the padding itself. The displayed ranges, 100 px graph, and disclosures were unchanged by the copy clarification.

The TestPlatform regression checks the explanation's full painted bounds against the Results viewport, checks that it precedes the chart row, and confirms the density chart still has a 100 px graph at both supported sizes. The GPUI TestPlatform adapter does not expose an accessibility tree, so its optional tree assertion is not exercised there; existing chart-description unit tests cover the padding explanation, and the native Wayland critic will verify exported accessibility text.

Focused validation:

- `CARGO_TARGET_DIR=/home/nick/dev/fluxion/target/workbench-ui cargo +1.97.1 test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support --bin electrocad-workbench-prototype results_y_range_explanation_is_fully_visible_before_charts_at_compact_and_wide_sizes -- --nocapture` — 1 passed.
- `cargo +1.97.1 fmt --manifest-path prototypes/workbench-ui/Cargo.toml -- --check` — passed.
- `git diff --check` — passed.

Full validation:

- `CARGO_TARGET_DIR=/home/nick/dev/fluxion/target/workbench-ui cargo +1.97.1 test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support --bin electrocad-workbench-prototype` — 443 passed, 0 failed.
- `CARGO_TARGET_DIR=/home/nick/dev/fluxion/target/workbench-ui cargo +1.97.1 clippy --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support --bin electrocad-workbench-prototype -- -D warnings` — passed.
- Root and nested prototype `cargo +1.97.1 fmt --check` — passed.
- `CARGO_TARGET_DIR=/home/nick/dev/fluxion/target/workbench-ui cargo +1.97.1 build --manifest-path prototypes/workbench-ui/Cargo.toml --bin electrocad-workbench-prototype` — passed.
- Independent source review approved this exact source hash with no blocker; see [P3 #60 source review](source-review-p3-60.md).

GPUI TestPlatform has no active AccessKit adapter, so `Window::debug_a11y_tree_json()` returns `None` in this test environment. An attempted unconditional `.expect(...)` made the focused test fail and was reverted; the tree assertions remain conditional, consistent with the other TestPlatform accessibility checks. This is a test-platform limitation, not an application accessibility claim; the fresh native Wayland review should verify the exported text.

Native Hyprland Wayland review confirmed the complete caption is visible at the initial Results scroll position at both supported sizes, the chart-group focus paths remain visible, and the one-hour run retains 3,600 reports. Native AT-SPI also found that the visible caption is not a standalone exported node, although the rule remains in the expanded chart-details paragraph; P3 #61 tracks that accessibility improvement. The P3 #60 native binary used the older ambiguous wording, as detailed in the [native report](../results-y-range-explanation-p3-60-wayland/report.md). See also the [original native finding](../results-chart-group-focus-p59-wayland/report.md).
