# Energy display units — independent source review

## Review scope

Reviewed the uncommitted Results-only J/Wh/kWh selector, ledger and dashboard
formatting, tolerance presentation, state/event handling, unit tests,
two-size TestPlatform interaction, backlog text, and implementation evidence.
No production source was changed during this review.

## Findings

- **Conversion and physical state:** The display factors are `1`, `3600`, and
  `3_600_000` joules per selected unit. Values are divided only for rendering;
  signs are preserved. Workbench view state defaults to J and is not added to
  the project, simulation snapshot, energy ledger, or CSV path. The dashboard
  residual and all ledger rows, including aggregate wire storage and ambient
  heat, follow the selection. Non-J accessible values retain the original
  round-trip joule value.
- **Tolerance semantics:** Absolute tolerance, raw residual, scale, allowed
  bound, and assessment remain in joules. Both visible and accessible text
  identifies J and explains that selecting a display unit does not change the
  assessment. No solver, accounting, or acceptance calculation is altered.
- **Interaction and accessibility implementation:** The options use a named
  AccessKit RadioGroup with three RadioButtons, selected state, a single
  selected-option Tab stop, focus feedback, Left/Right cycling, and wrap.
  Pointer selection and keyboard changes only update the view-state unit. The
  TestPlatform regression confirms focus and that the result, ledger, run ID,
  plot identity, status, and tolerance input/assessment state remain unchanged.
- **Layout and test limits:** TestPlatform verifies all three controls fit
  within the window and selector without overlap at 1000×700 and 1256×756; it
  also checks the joule tolerance panel remains in-window after scrolling to
  the Results bottom. TestPlatform does not activate AccessKit, and its
  `debug_a11y_tree_json()` returns `None`; rendered-tree assertions are
  conditional. Pure tests cover selected accessible names and unit provenance.
  These live checks were subsequently completed and are recorded in the [round
  52 Wayland report](wayland-critic/report.md). The critic verified rendered
  bounds, named radio states, converted values and focus transitions at both
  sizes. Orca speech and physical input remain untested.
- **Documentation and scope:** Backlog item 33 is complete following the live
  review. The implementation note accurately states the display-only boundary
  and does not claim that TestPlatform validates speech or a live accessibility
  tree.

No numerical, source, or documentation blocker found. The subsequent live
Wayland UX review passed; see its report for the interaction scope and limits.

## Independent validation

- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support energy_display -- --nocapture` — 2 passed.
- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support energy_ledger_accessibility_exposes_exact_rows_and_keeps_run_totals_distinct_from_samples -- --nocapture` — 1 passed; exercises both 1000×700 and 1256×756.
- `cargo clippy --manifest-path prototypes/workbench-ui/Cargo.toml --all-targets --features gpui-test-support -- -D warnings` — passed.
- `cargo fmt --manifest-path prototypes/workbench-ui/Cargo.toml -- --check` — passed.
- `git diff --check` — passed.

The implementation validation transcript records the 333-test full prototype
suite and successful debug build.
