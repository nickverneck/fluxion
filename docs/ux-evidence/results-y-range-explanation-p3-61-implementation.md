# P3 #61 implementation

- Source: `prototypes/workbench-ui/src/main.rs`
- SHA-256: `794743f6dee3b829bda969d50a97e14c217a03c9f55f73605db987d04a76b234`
- Status: implementation, tests, independent source review, and native Wayland AT-SPI validation passed. Spoken screen-reader output remains unverified because Orca is not installed in the review environment.

The focused chart-group description now appends a concise, unit-aware sentence after the existing series semantics: “Y-axis padding uses 5% of data span; near-constant data uses 5% of the largest of 1 unit and the absolute values of the data minimum and maximum.” The generated sentence substitutes the chart's unit and applies to current (A), voltage (V), temperature (°C), and current-density (A/m²) charts. The visible caption and expanded plot-details description use the same scale-before-5% rule. This wording corrects a review finding: “max magnitude floored at 1 unit” could be misunderstood as a 1-unit minimum on the padding itself. The calculation is `5% × max(1 unit, |minimum|, |maximum|)`; zero-valued data therefore receives ±0.05 unit padding. The group accessible name and expanded details structure remain unchanged.

The focused unit test verifies the exact generated description for all four chart units, preservation of each series-semantics prefix, the unit-specific scale floor, and the absence of expanded range/rendering prose. A numerical regression confirms zero data uses a 1-unit magnitude scale before applying 5%, producing ±0.05 unit. The existing TestPlatform chart-focus checks remain in place and pass with the full suite. TestPlatform does not expose an AccessKit tree, so this change does not claim that its generated accessibility node or spoken focus output was verified there.

Validation on Rust 1.97.1:

- Focused `chart_group_focus_description_preserves_series_semantics_and_adds_unit_aware_padding` test — 1 passed.
- Focused `zero_data_uses_one_unit_magnitude_scale_before_five_percent_padding` test — 1 passed.
- Full prototype suite with `gpui-test-support` — 444 passed, 0 failed.
- Strict Clippy with `-D warnings` — passed.
- Root and prototype `cargo fmt --check`, and `git diff --check` — passed.

The fresh [source review](results-y-range-explanation-p3-61-source-review.md) passed on the source SHA above. Native Hyprland Wayland review at 1000×700 and 1256×756 confirmed that all four chart groups export the corrected unit-aware description, the current-density focus description retains its series semantics and accessible name, and the expanded detail disclosure remains intact. The one-hour run retained 3,600 reports; focus and disclosure traversal left all eight ledger entries unchanged. See the [native report and evidence](results-y-range-p3-61-wayland/report.md). Orca is not installed, so actual spoken focus output remains an explicit open acceptance item; the native review verified the AT-SPI names, descriptions, and focused state but does not claim speech verification.
