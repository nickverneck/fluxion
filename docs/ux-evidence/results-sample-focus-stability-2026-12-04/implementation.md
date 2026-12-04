# Results sample focus stability — 2026-12-04

## Change

The Wayland critic measured the pinned Results row at 39 px before keyboard focus and 41 px after focusing Previous. The button's focus style changed its border from 1 px to 2 px, increasing the row height and moving the Current chart by 2 px while Results remained at the same scroll position.

Previous and Next now keep their 1 px border while focused. Keyboard focus changes the border to the accent color and applies a distinct focus fill (`#1b2f40`). The accent border has at least 3:1 contrast against the normal button fill, checked by the GPUI regression test.

## GPUI regression coverage

`sample_navigation_keyboard_focus_preserves_geometry_at_compact_and_wide_sizes` uses GPUI's test window at 1000×700 and 1256×756. It focuses the Results tab in pointer modality, then uses Tab to focus each available navigation control. It checks the pinned row, both navigation buttons, and the Current chart before and after keyboard focus, with a 0.01 px comparison tolerance. It also verifies the active focus handle and focus cue palette.

The test covers Previous and Next at the middle sample. At the first and last samples it verifies Tab skips the unavailable button and focuses the remaining navigation control. The Results tab has its own 2 px keyboard focus border, so the test starts from pointer modality to isolate the sample navigation focus transition.

Bounds below were captured from the GPUI test window before and after focusing Next at the first sample. Each bound was unchanged; the test repeats component-by-component equality checks for all enabled controls and boundary states.

| Window | Pinned row `(x, y; width × height)` | Previous `(x, y; width × height)` | Next `(x, y; width × height)` | Current chart `(x, y; width × height)` |
| --- | --- | --- | --- | --- |
| 1000×700 | `(176, 121.5; 602 × 39.5)` | `(642, 126.5; 76 × 29.5)` | `(722, 126.5; 47 × 29.5)` | `(176, 216; 195.5 × 292.5)` |
| 1256×756 | `(244, 121.5; 712 × 39.5)` | `(820, 126.5; 76 × 29.5)` | `(900, 126.5; 47 × 29.5)` | `(244, 216; 232 × 292.5)` |

## Validation

- Focused GPUI regression: passed.
- Full workbench suite: `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support` — 303 passed, 0 failed.
- Strict Clippy: `cargo clippy --manifest-path prototypes/workbench-ui/Cargo.toml --all-targets --features gpui-test-support -- -D warnings` — passed.
- Build: `cargo build --manifest-path prototypes/workbench-ui/Cargo.toml` — passed.
- Formatting: `cargo fmt --all` — passed.
- Diff check: `git diff --check` — passed.

## Limitations

The geometry and cue checks run in GPUI's test platform; no new live Wayland screenshot was captured. The supplied Wayland measurement is the before-change evidence. The test confirms the focus styling is applied through keyboard Tab navigation and that its declared palette remains high contrast, but it does not inspect compositor-rendered pixels.
