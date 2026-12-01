# Routed project accessibility fixes — independent source review

## Outcome

No blocking source issue found. The application now assigns polite live-region semantics to project feedback and an explicit disabled flag to project inputs/actions while they are inactive. Long compact errors retain their complete accessible string and show a visible ellipsis when shortened. The current reports correctly leave P2 #4 open until the rebuilt application is checked through AT-SPI; this source review does not establish runtime tree export or spoken output.

## Findings

- `project-action-feedback` has a stable element ID and `Role::Status`; its `.a11y_synthetic_children` callback calls `set_project_feedback_live_region` on `builder.parent_node()`, setting `Live::Polite`. The element label is still `feedback.accessible`, which retains the complete error/notice while the child text displays the compact form. The callback therefore mutates the actual status node rather than adding a duplicate synthetic child.
- Both project name and path fields have IDs and `TextInput` roles, and their callback sets or clears AccessKit's disabled property from the existing `enabled` value. Save/Open and the other project action buttons use the same pattern with IDs and `Button` roles. Their handlers and focus behavior are still only attached in the `enabled` branch.
- The pinned GPUI API confirms this callback path: `StatefulInteractiveElement::a11y_synthetic_children` runs only for an element that contributed an ID/role node; `A11ySubtreeBuilder::parent_node()` returns that current AccessKit node mutably. The reviewed controls satisfy those requirements. No GPUI fork or dependency change is needed.
- `compact_project_path_error` passes the concise `Open failed · filename` / `Save failed · filename` string through a 33-character truncation helper, appending U+2026 when truncated. `project_panel_feedback` independently preserves the complete error in `accessible`. The regression test checks the visible ellipsis, the short filename case, and full accessible error preservation.
- The live-region test asserts `Role::Status`, the full label, and `Live::Polite`; disabled-state tests cover set and clear for both `TextInput` and `Button` roles. These test the shared property helpers, while the builder wiring is directly visible in the source. Fresh AT-SPI inspection remains necessary to verify actual adapter output.

## Formatting-only diff

The only unrelated `main.rs` edits are three rustfmt line-wrapping changes in `properties_focus_target_after_tab` near lines 107–118. They are semantically identical and appear to be required by the current formatter check; no unrelated behavior change was found.

## Validation performed

- `git diff --check` — passed.
- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml simulation_action_accessibility_tests` — 5 passed, 0 failed.
- The implementation report records the full 188-test prototype suite, workspace tests, strict Clippy, build, and formatting checks; I did not rerun those broader checks.

## Runtime limitation

The source changes are plausible and covered by focused tests, but runtime AT-SPI registration, disabled-state exposure, and the live announcement event still require a fresh app launch and inspection on the repaired accessibility bus. Orca is not installed, so actual spoken audio should not be claimed without a later screen-reader check.
