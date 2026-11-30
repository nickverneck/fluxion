# Round 36 implementation report — focused material reveal after resize

Date: 2026-11-30

## Change

The material radio group now records the painted bounds of its Copper and Aluminum controls. When the window size changes while one of those controls is focused in the Design inspector, the workbench waits for the resized layout to paint and then applies the existing minimal inspector-reveal calculation to that focused control. The reveal keeps the 4 px focus-marker inset, leaves the offset unchanged when the control is already visible, and clamps movement to the scrollable range. The Material radio group and existing Left/Right and Tab behavior are unchanged.

## Validation

- The shared reveal helper has pure tests for an already-visible target, minimum movement for top- and bottom-clipped targets, and clamping at the scroll boundary.
- The fresh round-35 Wayland critic reproduced the issue: Copper was fully visible at 1000×700 and clipped at the inspector top after resizing the same focused client to 1256×756.
- A fresh independent code review found no blocker. It noted that the resize callback itself has no direct unit test; the live same-client retest covers that path.
- The fresh round-36 Wayland retest passed on the same client: keyboard-focused Copper stayed fully visible through the 1000×700 to 1256×756 resize, reverse resize, and repeated cycle, with no extra inspector scroll jump.
- Rust 1.97.1 validation passed: root workspace tests (82 passed), prototype tests (103 passed), strict Clippy and `cargo check` in both workspaces, formatting checks, and `git diff --check`.

See the [independent round-36 UX retest](ux-review-workbench-round36-focus-ux-critic.md) and its [verified captures](ux-evidence/workbench-round36/).

## Limits

This resize reveal applies to the focused Copper/Aluminum controls in the Design wire inspector. It does not validate X11, high-DPI, or screen-reader behavior.
