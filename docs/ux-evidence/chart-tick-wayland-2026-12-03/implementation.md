# Collision-aware chart Y-axis labels

## Change

Chart value ticks retain their existing compact labels when those labels are distinct. When rounding would make two or more ticks look identical, the chart increases precision across that axis until the labels differ. The chart keeps each `f64` tick and plotted sample unchanged. It measures the rendered labels with GPUI's text shaper and widens the Y-axis column as needed; the X-axis alignment follows the same width.

The existing single-value formatter remains in use for time ticks and range summaries. Aligning the padded range summary with expanded tick precision is tracked separately as [P2 #23](../../backlog.md#p2--workbench-ux-follow-up).

## Validation

- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support` — 286 passed.
- `cargo clippy --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support --all-targets -- -D warnings` — passed.
- `cargo fmt --manifest-path prototypes/workbench-ui/Cargo.toml -- --check` — passed.
- `git diff --check` — passed.
- Fresh source review — no blockers; see [source review](source-review.md).
- Native Hyprland Wayland review — 12 Ω load, Run Until 3 s, Results inspected at 1000×700 and 1256×756. Ticks were distinct and fit at both sizes; exact report data matched the prior reference capture. See the [critic report](critic-report.md).
