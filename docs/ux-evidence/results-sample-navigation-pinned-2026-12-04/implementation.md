# Pinned retained-sample navigation

## Change

The Results panel now keeps the selected sample label and its existing Previous/Next controls in a fixed row below the Results scroll hint. The row stays visible while the charts, selected-sample values, energy ledger, and tolerance section scroll. The row identifies the selected report index and its time; the final energy ledger continues to identify cumulative run time independently.

The compact electrical values, conductor temperatures, and opt-in exact-value disclosure remain in the sample inspector after the charts. Navigation controls are no longer inside that scrollable inspector. Focusing or activating Previous/Next does not scroll the charts; the interaction regression checks that the Results offset remains unchanged at a middle scroll position. Reaching a sample boundary still transfers focus to the control that remains available, and changing samples still closes the exact-value disclosure.

Tab order follows the new layout: Results tab, Previous, Next, charts, chart disclosures, sample-value disclosure, then design controls. The implementation has one control creation for each navigation direction, with stable selectors used by the visual regression. When AccessKit tree output is active, the regression also counts one accessible entry per control.

## Validation

The GPUI layout and interaction regression uses fresh Workbench state at 1000×700 and 1256×756. It checks that the navigation row remains at the same bounds at the top, middle, and bottom of Results scrolling; Previous and Next fit on the same row; the row does not overlap Results scroll controls, camera controls, or chart-detail controls; and the exact-value disclosure remains after the chart disclosures.

The interaction portion checks that a single Next click changes the selected report from 1 s to 2 s, boundary transitions move focus to the enabled neighboring control, and navigation through the final 3 s sample leaves the cumulative ledger values and 3 s ledger endpoint unchanged.

The pinned GPUI TestPlatform does not activate its AccessKit adapter, so `debug_a11y_tree_json()` returns `None` in this automated harness. When the tree is available, the regression counts exactly one AccessKit entry for each Previous/Next accessible name at each sample boundary. In this harness it instead checks the unique rendered control selectors, the shared explicit Button names (including the unavailable boundary name), and the boundary Tab-stop state. Native screen-reader tree output still needs the separate Wayland review.

Commands completed successfully:

- `cargo test --features gpui-test-support retained_sample_navigation_stays_pinned_at_compact_and_wide_sizes -- --nocapture` — 1 test passed at both sizes.
- `cargo test --features gpui-test-support` — 302 passed, 0 failed.
- `cargo clippy --all-targets --features gpui-test-support -- -D warnings` — passed.
- `cargo build` — passed.
- `cargo fmt --check` and `git diff --check` — passed.

## Remaining review

This report covers automated source and GPUI harness validation. A fresh native Wayland pass should confirm the visual row and live AccessKit/AT-SPI entries at both sizes and at top, middle, and bottom scroll positions. No physics or cumulative result data is modified by sample navigation.
