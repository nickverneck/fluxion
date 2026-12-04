# Hierarchy TreeItem Action.Click analysis

## Finding

The hierarchy row advertises `TreeItem` and `aria_selected`, and has a pointer/keyboard `.on_click` handler, but registers no explicit AccessKit `Action::Click` listener ([main.rs:9635](/home/nick/dev/fluxion/prototypes/workbench-ui/src/main.rs:9635)). GPUI therefore exposes the Click action because a click listener exists ([div.rs:3643](/home/nick/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/bite-gp-authoring-1.25.203/src/elements/div.rs:3643)), then handles an accessibility Click through its generic fallback: it sends synthetic mouse-down/up events at the center of the accessible node bounds ([window.rs:7809](/home/nick/.cargo/registry/src/index.crates.io-1949cf8c6b557f/bite-gp-authoring-1.25.203/src/window.rs:7809)). That coordinate-based fallback is not reliably selecting this row, particularly when the row is outside the hierarchy viewport. The exact reason the fallback also missed the visible/focused reproduction is not established; it may involve the synthesized coordinates and hit testing.

AT-SPI's `Action.Click` returning `true` only confirms that its adapter accepted and queued an `ActionRequest`; it returns `true` after dispatch without checking the application's selected state ([node.rs:1107](/home/nick/dev/fluxion/prototypes/workbench-ui/vendor/accesskit_atspi_common/src/node.rs:1107)). The result is therefore compatible with the observed no-op.

There is already a working pattern on the component-library role links: an explicit `on_a11y_action(Action::Click, ...)` focuses the role control and calls the same selection action ([main.rs:8871](/home/nick/dev/fluxion/prototypes/workbench-ui/src/main.rs:8871)). GPUI's `Window::handle_a11y_action` invokes a matching explicit listener and returns before its synthetic mouse fallback ([window.rs:7788](/home/nick/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/bite-gp-authoring-1.25.203/src/window.rs:7788)). This is the most direct fix.

## Minimal implementation

Add an explicit `Action::Click` handler to `tree_row`, capturing the row `FocusHandle` and a weak Workbench entity as the component-library link does. In the handler, call `request_role_selection_from_control(part, ...)` exactly once. If route-draft confirmation is pending, preserve the helper's focus transfer to the confirmation control. Otherwise set the keyboard-focused hierarchy role, reveal its scroll anchor, focus the TreeItem, and notify. Reuse the current selection path so dirty route drafts still require confirmation and completed results are not reset.

Keep pointer activation on the existing `.on_click`. Do not add Enter/Space key handlers: GPUI synthesizes one click from a focused `.on_click` element on Enter/Space key-up, and a second custom key handler could double-activate it ([div.rs:2944–3172](/home/nick/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/bite-gp-authoring-1.25.203/src/elements/div.rs:2944)). An explicit AccessKit listener takes a separate path and bypasses the generic pointer synthesis, so it can share the selection semantics without firing twice.

## Validation plan

- Add focused unit or GPUI-view coverage for selecting each hierarchy role through the shared selection policy, idempotent selection, dirty-route confirmation, selected-state metadata, and unchanged completed Results. Existing tests cover route-draft selection policy but do not exercise a hierarchy row's AccessKit action.
- On native Wayland, use AT-SPI `Action.Click` on Load while visible/focused and while offscreen. Confirm `aria-selected` moves from Battery to Load, Load properties appear, focus remains on the intended row when no draft confirmation is pending, and the completed Run ID, reports, and ledger remain unchanged.
- At both 1000×700 and 1256×756, verify pointer click and focused Enter/Space each select exactly once and leave the expected visual selection/focus state. Also check the dirty route-draft path still moves focus to its confirmation controls rather than discarding the draft.

No source files were changed and no tests or GUI were run for this analysis.
