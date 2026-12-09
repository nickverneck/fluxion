# Independent source review: compact terminal-editor action labels

**Verdict: approved; no blocking source issue found.** Reviewed `prototypes/workbench-ui/src/main.rs` SHA-256 `7b9fc6bf0bc1ebc34861ccda7b2eaf27514673e86680334d0fbdde58760b520c` (git blob `0ad764c77ef2023c059ac192d3de0ae57f9995a9`).

The change reduces horizontal padding by one spacing step and applies non-wrapping whitespace to each action and its text wrapper. This preserves the existing outer button elements, explicit Button roles and accessible names, focus tracking/tab indexes, click handlers, disabled-state semantics, and scroll-reveal bounds. The added debug selectors identify only the label wrappers for layout inspection.

The TestPlatform helper measures Apply, Remove, and Cancel label bounds and requires Remove/Cancel heights to equal the one-line Apply height within 1 px. It runs both immediately after guard reveal and after the saved-value intermediate at 1000×700 and 1256×756, alongside the existing button viewport-bound checks. This catches the prior two-line wrapping. The focused regression passed **1/1**, related terminal-location tests passed **18/18**, `cargo +1.97.1 fmt --all -- --check` passed, and `git diff --check` passed.

The fresh native Wayland critic confirmed that all three labels are fully visible, single-line, and unclipped at 1000×700 and 1256×756, with unchanged accessibility semantics and working pointer/keyboard activation. See the [native report](wayland-critic/report.md).
