# Compact project feedback ellipsis — independent source review

## Outcome

No blocking source issue found in the follow-up. GPUI's width-aware text ellipsis is applied only to feedback marked `single_line`; full-width detailed error feedback continues to render without that style. The accessible label remains the complete underlying error, and the deterministic compact Open/Save strings still have regression coverage. This is a source review; the narrow-window renderer behavior still needs the fresh Wayland check.

## Findings

- The `.text_ellipsis()` style is chained inside `.when(feedback.single_line, ...)` beside `whitespace_nowrap()` and `overflow_hidden()`. In `project_panel_feedback`, detailed non-compact errors set `single_line` only when the visible text differs from the complete error; compact path errors produce a filename summary, and compact notices set `single_line` from `compact`. Ordinary multi-line feedback remains outside the style branch.
- The compact error continues to carry two strings: `visible` is the shortened Open/Save filename summary, while `accessible` is the complete error. The status element passes `feedback.accessible` to `.aria_label(...)`; the renderer style changes only visible text layout.
- The exact focused regression checks remain in place: short Open text is `Open failed · missing.json`; long Open is `Open failed · no-such-electrocad-…` (34 Unicode characters including the ellipsis); long Save is `Save failed · very-long-electroca…`. The long-error case also asserts the complete error is the accessible string.
- The follow-up does not change the AccessKit wiring: the feedback node remains `Role::Status`, the live callback sets `Live::Polite` on `builder.parent_node()`, and project inputs/buttons continue setting or clearing disabled state on that actual parent node. Their tests still cover polite live status and both disabled/enabled states.
- GPUI 0.2.2's local API documentation defines `text_ellipsis()` as truncating overflowing text with an ellipsis. That matches the intended width-aware behavior and requires no renderer/dependency change.

## Validation performed

- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml simulation_action_accessibility_tests` — 5 passed, 0 failed.
- `git diff --check` — passed before adding this report.

## Remaining runtime check

The source and focused tests establish the style branch, accessible-name preservation, and helper semantics. They do not establish how the final glyphs lay out at 1000×700 or another narrow viewport. Recheck the rebuilt Wayland app at the previously failing size and verify that the long filename visibly ends in an ellipsis while the accessible status still exposes the full error.
