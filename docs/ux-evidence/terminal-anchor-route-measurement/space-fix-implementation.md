# Saved-terminal selector Space activation fix

## Defect and change

The native Hyprland review found that a focused Space press advanced the saved-terminal selector twice, skipping Battery negative. This occurred at 1000×700 and 1256×756 with both isolated `send_shortcut Space` and explicit key-down/up input. Pointer activation advanced once.

The selector already has an `on_click` handler. Its keydown handler now follows the route-point button pattern: it handles only Tab and Shift+Tab focus navigation. Enter and Space are left to GPUI's synthesized button click, so one keyboard activation cannot run both the manual keydown action and the click action.

The TestPlatform fixture now has all four saved terminal IDs. At both window sizes it verifies the expected order Battery positive → Battery negative → Load A → Load B → Battery positive. For each Space step, the keydown itself must leave the target unchanged, followed by exactly one synthesized-click event that advances one ID. Enter is checked the same way; pointer click and Tab-to-Measure remain covered. Measurement still returns exactly 13 m for the explicit `(3, 4, 12) m` fixture and preserves project, run, energy, and immutable plot state.

## Validation

Commands run from `prototypes/workbench-ui` unless otherwise noted:

| Command | Result |
|---|---|
| `cargo test --features gpui-test-support saved_terminal_anchor_target_is_pointer_keyboard_and_tab_reachable_and_read_only` | 1 passed, 0 failed; 24.00 s |
| `cargo test --features gpui-test-support --quiet` | 440 passed, 0 failed; 48.09 s |
| `cargo clippy --features gpui-test-support --all-targets -- -D warnings` | Passed |
| `cargo check --features gpui-test-support --all-targets` | Passed |
| `cargo build --bin electrocad-workbench-prototype` | Passed |
| `cargo fmt --all -- --check` | Passed |
| `git diff --check` | Passed before this report/backlog edit; rerun after final review edits |

TestPlatform does not synthesize native button activation from a key event. Its regression therefore separates the keydown (no manual cycle) from one simulated GPUI click and asserts exactly one step through all four IDs. The fresh native Wayland retest must verify the keydown-plus-synthesized-click behavior before P2 #57 is closed.

## Handoff

No commit or push was made. Fresh source review and native Wayland retest of this fix are pending. The original native report and four isolated reproductions remain in [the Wayland evidence folder](wayland-review/); P2 #57 stays open until the retest passes.
