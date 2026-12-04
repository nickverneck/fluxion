# Hierarchy TreeItem AccessKit Click implementation

## Change

Hierarchy rows now register an explicit AccessKit `Action::Click` listener. The listener calls the same guarded role-selection path used by pointer selection and keyboard navigation. It focuses and reveals the requested TreeItem when selection can proceed. If an unapplied route-point draft requires confirmation, the existing guard keeps the current selection and transfers focus to the Discard/Keep controls.

The ordinary `.on_click` pointer path and GPUI's synthesized Enter/Space activation remain unchanged. No custom Enter/Space handler was added. The TreeItem also has a stable debug selector for GPUI layout tests.

## Regression coverage

Three GPUI tests cover:

- Direct accessible-activation semantics: role selection, TreeItem focus, selected state in the AccessKit debug tree when available, idempotent repeat activation, and preservation of the completed result cache, run ID, and status.
- Dirty route-point draft: role selection remains pending, the original selection stays active, focus moves to the existing confirmation controls, and completed results remain installed.
- Pointer click and focused Enter/Space: all three paths reach the expected selected role through the existing click handler and preserve the same completed result/run ID.

The test harness cannot dispatch an AccessKit action request through GPUI's private platform callback, so the direct-action test exercises the shared handler method. Native Wayland/AT-SPI action delivery, visible/offscreen row behavior, and physical pointer behavior remain pending the independent UX critic.

## Validation

- Focused GPUI tests: 3 passed.
- Full workbench suite: 297 passed, 0 failed.
- Workbench build: passed.
- Strict all-target Clippy with `gpui-test-support` and `-D warnings`: passed.
- `cargo fmt --all` and `git diff --check`: passed.

See the [read-only root-cause and acceptance analysis](analysis.md) and the [original Wayland reproduction](../chart-cache-wayland-2026-12-04/critic-report.md#accessibility-finding--hierarchy-tree-item-click).
