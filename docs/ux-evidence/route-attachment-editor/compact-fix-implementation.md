# Symbolic route attachment compact and context fix

**Status:** Implemented; full-suite validation and independent source/Wayland reviews passed
**Backlog:** P1 #45

## Changes

- A successful role change through the hierarchy/viewport selection path closes
  the active terminal chooser and clears route-attachment success and error
  feedback. Discarding a route-coordinate draft into another role applies the
  same cleanup. The saved attachment vector is unchanged.
- Opening a terminal chooser requests visibility for the currently focused
  named terminal. The chooser's prepaint callback now reveals that focused
  choice, rather than aligning the entire taller chooser to the bottom of the
  short Properties viewport. Choice-button Tab and Shift+Tab handling requests
  a fresh reveal after moving focus, so reverse traversal back to Battery
  positive restores its visible focus outline.
- Each endpoint row stacks its value above its Associate/Change and Remove
  actions. The full-width accessible value is a named paragraph; at compact
  widths the text wraps at word boundaries without sharing a narrow column
  with the actions. Symbolic-only/no-contact/no-connectivity/no-netlist/no-
  current-direction copy remains unchanged.

## Focused validation

`cargo +1.97.1 test --manifest-path prototypes/workbench-ui/Cargo.toml
--features gpui-test-support
route_attachment_editor_preserves_run_state_and_round_trips_at_supported_sizes
-- --nocapture` passed (1 test). That TestPlatform case runs at 1000×700 and
1256×756 and verifies the focused first choice is fully within Properties on
open, Tab moves to a visible Battery-negative choice, Shift+Tab returns to a
visible Battery-positive choice, and an authored endpoint value receives at
least 140 px of layout width. It also verifies that role changes clear the
chooser/error/notice without changing attachments and that the later attachment
edit preserves route geometry, terminal locations, camera, report/ledger/run
state, and V5 serialization.

`cargo +1.97.1 fmt --manifest-path prototypes/workbench-ui/Cargo.toml` ran
before the focused test. Final candidate validation also passed:

- Focused route attachment tests: 5 passed.
- Full TestPlatform suite: 396 passed.
- Strict Clippy with `--all-targets --features gpui-test-support -- -D warnings`.
- All-target check, normal build, format check, and `git diff --check`.

## Native review result

Fresh native Wayland at 1000×700 and 1256×756 confirmed the focused first
choice and its ring stay visible on chooser open and Shift+Tab return. The
endpoint value and actions remain readable in the compact inspector. Switching
roles clears the stale error and chooser while retaining the saved association.
Workbench Save/Open changed only the intended V5 `route_attachments`; the
model, routes, terminal locations, and other project data remained equal.
See the [source review](compact-fix-source-review.md) and [native retest with
evidence](compact-fix-wayland-review/report.md).
