# Chart range summary precision implementation

## Change

The chart header's padded Y-range summary and chart accessible name now use the precision selected for the same two-interval Y axis. When compact tick labels collide, the axis picks a shared higher precision; the summary formats its minimum and maximum with that same choice. When tick labels remain distinct at the existing compact precision, the summary retains its prior formatting.

The padded `PlotRange`, plotted report samples, and full-precision range in expanded chart details are unchanged. The reported values now summarize as `25.007–25.023 °C`, matching the visible outer tick labels.

## Regression coverage

- The 25 °C case verifies three axis labels (`25.007`, `25.015`, `25.023`), matching range-summary endpoints, an aligned chart accessible name, and preservation of full-precision expanded details.
- A unique coarse axis verifies existing labels and summary (`1.9`, `2`, `2.1` and `1.9–2.1`) remain compact.
- Negative values preserve their signs when the axis expands precision, and small scientific-notation ranges preserve enough exponent precision to match distinct tick labels.

## Validation

- Focused range-summary regression tests: 3 passed.
- Workbench prototype tests: 275 passed, 0 failed.
- Strict all-target Clippy: passed with `-D warnings`.
- Workbench build: passed.
- `cargo fmt --check`: passed after the added coverage.
- `git diff --check`: passed after the added coverage.

Native Wayland verification is pending; this implementation is not marked complete in the backlog until a fresh critic confirms the visible chart summary and accessible name.
