# Results sample focus stability — source review

## Review result

**Blockers: none.** The focus style keeps the existing 1 px border and changes only its color and background. The regression reaches Previous and Next through simulated Tab input and compares their rendered bounds, the pinned navigation row, and the Current chart before and after focus.

## Findings

- In `prototypes/workbench-ui/src/main.rs`, the navigation button retains `.border_1()` and `results_sample_navigation_focus_style` only refines `border_color` and `bg`. It does not alter padding or border width. The passing GPUI bounds assertions corroborate that focusing navigation does not resize or move the row, either button, or Current chart (within 0.01 logical px).
- The cue uses accent `#62d6d0` and focus fill `#1b2f40`; the normal button fill is `#1b2330`. The test's WCAG relative-luminance calculation checks the accent against the normal fill at a minimum of 3:1. Independently calculated values are 9.06:1 against the normal fill and 7.89:1 against the focus fill. The style is attached with `.focus_visible(...)`, so it is the keyboard-focus cue.
- The GPUI test starts by focusing the Results tab in pointer modality, then calls `simulate_keystrokes("tab")`. It asserts the direction-specific `FocusHandle` is focused. From the middle sample, Next requires two Tab presses because Previous is first in the sequence. At the first and last samples, the unavailable neighbor is skipped and the remaining control is reached. This exercises sequential keyboard focus rather than directly focusing Previous or Next. The test does not inspect compositor-rendered pixels or explicitly assert `last_input_was_keyboard()` after Tab; visual cue verification is the wired GPUI focus-visible style plus palette/contrast assertions, not a pixel snapshot.
- Both navigation controls stay painted at all three samples; `focus.tab_stop(enabled)` and `.tab_stop(enabled)` remove the unavailable control from sequential focus while preserving its painted/accessibility presence. The regression checks both control bounds even when one is unavailable.
- The implementation note's displayed bound values are not printed by the regression. The regression does independently verify before/after equality for all four bounds at both window sizes and every enabled-control/boundary state.

## Validation rerun

- Focused GPUI regression: `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support sample_navigation_keyboard_focus_preserves_geometry_at_compact_and_wide_sizes -- --nocapture` — 1 passed.
- Full workbench GPUI suite: `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support` — 303 passed, 0 failed.
- Strict Clippy: `cargo clippy --manifest-path prototypes/workbench-ui/Cargo.toml --all-targets --features gpui-test-support -- -D warnings` — passed.
- Build: `cargo build --manifest-path prototypes/workbench-ui/Cargo.toml` — passed.
- Formatting check: `cargo fmt --all -- --check` — passed.
- Whitespace check: `git diff --check` — passed.

An initial focused command included `--exact` without the module-qualified test name and selected zero tests; it was immediately rerun without `--exact` and selected/passed the intended test. No implementation files were changed during this review.
