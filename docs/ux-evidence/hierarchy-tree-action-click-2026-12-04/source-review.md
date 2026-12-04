# Independent source review: hierarchy TreeItem AccessKit Click

## Disposition

No source-level blockers found. The implementation installs an explicit Click listener on each hierarchy TreeItem, routes it through the same guarded selection path used by the other controls, and leaves pointer and GPUI Enter/Space activation on the existing click handler. Dirty route drafts preserve their selection and transfer focus to Discard/Keep.

## Findings

- `tree_row` now registers `Action::Click` explicitly. This follows the working Library role-link pattern. In the pinned GPUI `Window::handle_a11y_action`, a matching explicit listener is dispatched and the handler returns before the generic synthetic mouse-down/up fallback, addressing the observed unreliable coordinate-based path.
- `activate_hierarchy_role_accessibly` calls `request_role_selection_from_control` once. With no pending draft confirmation, it sets the keyboard-focused hierarchy role, reveals the row, and focuses its `FocusHandle`; with a pending confirmation it leaves focus with the existing Discard/Keep action and does not focus the requested row. The existing role-selection policy keeps the old selection until the draft is resolved.
- `aria_selected` continues to derive from the authoritative selected role. The source adds no mutation of the delivered result. The focused GPUI tests compare the preserved plot-cache `Arc`, visible run ID, and completion status for normal, repeated, and draft-confirmation activation paths.
- Pointer activation remains on `.on_click`; there are no custom Enter/Space handlers. This avoids a second activation path alongside GPUI's synthesized keyboard click. The added view test exercises pointer, Enter, and Space through that handler.

## Validation and limits

I inspected the current UI source, the new regression tests, the existing Library role-link handler, and the pinned GPUI action dispatch implementation. I did not run tests or the GUI. The implementation report records 297 passing workbench tests, a successful build, strict all-target Clippy, formatting, and diff checks.

The direct activation test calls the shared Workbench method because GPUI does not expose a test hook for dispatching a platform AccessKit action request. Therefore this source review does not establish AT-SPI Click delivery, visible/offscreen row behavior, physical pointer behavior, or focus visibility. Those remain for the fresh native Wayland critic.

## Source references

- `prototypes/workbench-ui/src/main.rs`: `request_role_selection_from_control`, `activate_hierarchy_role_accessibly`, `tree_row`, and `hierarchy_tree_accessible_activation_tests`.
- Pinned GPUI `window.rs`: matching `on_a11y_action` listeners return before the Click fallback; `div.rs`: `.on_click` exposes the Click action and synthesized activation semantics.
- [Implementation report](implementation.md) and [root-cause analysis](analysis.md).
