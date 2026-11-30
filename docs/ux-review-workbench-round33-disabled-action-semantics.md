# Simulation action disabled semantics — round 33

Date: 2026-11-30

## Change

Unavailable simulation action buttons now expose AccessKit's `Disabled` state
on the existing button node. Their accessible name continues to include
“unavailable”; enabled buttons retain their existing accessible names. Disabled
buttons remain outside sequential Tab order and have no click or keyboard
activation handler. Visible styling and simulation behavior are unchanged.

The pinned GPUI 1.25.203 `Div` API has no direct `aria_disabled` builder.
However, its documented `a11y_synthetic_children` callback provides a mutable
reference to the current AccessKit parent node after the node is pushed. The
button uses that callback to set or clear the AccessKit disabled bit on itself;
it does not create a duplicate synthetic control or require a GPUI fork.

Automated tests verify the accessible name and the AccessKit `Node` disabled
bit through enabled → disabled → enabled transitions. The pinned AccessKit
0.24.1 API provides `set_disabled`, `clear_disabled`, and `is_disabled`.

## Validation

- Prototype tests: 101 passed, 0 failed.
- Formatting check: passed.
- Strict Clippy (`--all-targets -- -D warnings`): passed.
- Prototype build: passed.
- `git diff --check`: passed.

## Linux AT-SPI mapping backport and live verification

The pinned `accesskit_unix 0.22.1` depended on `accesskit_atspi_common 0.19.1`,
which emitted `Enabled|Sensitive` for disabled Button nodes. This prototype now
uses a local patch of that narrow adapter crate. Its AT-SPI state mapping
backports [upstream AccessKit commit `6ee0558`](https://github.com/AccessKit/accesskit/commit/6ee0558): disabled nodes omit `Enabled` and `Sensitive`, while enabled read-only roles retain `ReadOnly`. The vendored crate retains its upstream
source metadata and MIT/Apache license files; see `vendor/accesskit_atspi_common/PATCHES.md`.

A private Xvfb/D-Bus session with AT-SPI enabled verified the live tree before
and after the patch. After the patch, enabled Run/Run Until Buttons returned
`0x43000900` (`Enabled`, `Sensitive`, `Focusable`, `Visible`, and `Showing`);
`Pause, unavailable`, `Resume, unavailable`, and `Cancel, unavailable` each
remained Button role and returned `0x42000000` (`Visible` and `Showing`, with
`Enabled` and `Sensitive` absent). The exact pre-patch and post-patch results
are recorded in the [private tree report](ux-review-workbench-round33-atspi-tree.md).
The private session used only temporary D-Bus/Xvfb state and made no system
settings changes.

Validation passed: 101 prototype tests, 82 headless workspace tests, formatting,
strict Clippy for both workspaces, and both builds. The live tree check verifies
AT-SPI role/name/state mapping, not spoken announcements, action delivery, or a
transition during an active simulation. Those checks and the broader display-
scale/task workflow remain under P1 #11.
