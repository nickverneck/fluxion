# Terminal editor action labels — implementation evidence

## Change

The terminal-location editor previously showed the three guarded actions inside the Properties width, but the flex buttons retained enough horizontal padding that “Remove” and “Cancel” wrapped at 1000×700. The action buttons now use one spacing step less horizontal padding and explicitly prevent label wrapping. Visible label wrappers have debug selectors so TestPlatform can measure text layout independently of button bounds. Accessible button roles, names, focus targets, click actions, and scroll-reveal behavior are unchanged.

## Automated validation

Extended `dirty_terminal_marker_pick_reveals_actions_and_resumes_after_apply_or_cancel` at 1000×700 and 1256×756. In addition to the existing four-edge action-bounds checks, the regression asserts that Remove and Cancel label heights match Apply's one-line height within 1 px, both while the guarded row is first revealed and after editing through the saved-value intermediate.

Validation passed:

- Focused guarded marker-pick regression: **1/1**.
- Related terminal-location filter: **18/18**.
- `cargo +1.97.1 fmt --all -- --check`.
- `git diff --check`.
- Strict all-target Clippy with `gpui-test-support` and `-D warnings`.
- Production release build.

## Limits

These are TestPlatform layout and focus checks. A native Wayland retest remains pending; P2 #64's prior native critique observed wrapping in the original source, and its fresh retest should confirm all three labels are on one line at 1000×700 and 1256×756.

## Source identity

- Source: `prototypes/workbench-ui/src/main.rs`
- SHA-256: `7b9fc6bf0bc1ebc34861ccda7b2eaf27514673e86680334d0fbdde58760b520c`
- Git blob SHA-1: `0ad764c77ef2023c059ac192d3de0ae57f9995a9`
