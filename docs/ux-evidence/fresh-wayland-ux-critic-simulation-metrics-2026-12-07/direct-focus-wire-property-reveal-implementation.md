# Direct accessibility focus reveal for wire properties

**Date:** 2026-12-07

## Context and diagnosis

The [native Wayland check](direct-focus-reveal-wayland-critic/report.md) found that AT-SPI `Component.grab_focus` marked an offscreen Return wire temperature field focused but did not reveal it. The earlier implementation depended on a GPUI focus-path listener. The pinned AccessKit path showed why a native test was necessary: AT-SPI `Component.grab_focus` sends `Action::Focus`; GPUI maps that action to the control's `FocusHandle` and calls `Window::focus`. It is not a keyboard event and does not request `ScrollIntoView`.

## Change

Each enabled wire numeric input and Apply button now handles AccessKit `Action::Focus` directly. The handler requests a deferred reveal, sets the associated GPUI focus handle, and schedules a refresh. The editor's prepaint callback then uses the freshly laid out label and control bounds to minimally reveal the focused row. Existing focus-path handling remains for ordinary GPUI focus changes. Sequential Tab stops and their order are unchanged.

Wire inputs and Apply buttons use GPUI's `focus` style rather than the keyboard-only `focus_visible` style. This gives a visible accent border for assistive-technology focus, which does not set keyboard input modality.

The action remains view-only. Tests verify that focus and reveal leave project revision/configuration, geometry, selection, run identity/status, and retained results unchanged.

## Test coverage

- The offscreen regression covers all five wire inputs and all five corresponding Apply buttons, for both Outbound and Return conductors at 1000×700 and 1256×756.
- Each target starts outside the Properties viewport. After the production focus helper runs, the editor must be visible and focused; the project and run state must remain unchanged.
- A visible AWG input case verifies that the same helper leaves the inspector offset unchanged at taller window sizes.
- Existing sequential Tab-order and reveal tests remain covered by the full suite.

The TestPlatform API does not expose raw AccessKit action injection. These tests invoke the production helper wired to `Action::Focus`; they do not replace the required native `Component.grab_focus` retest.

## Validation

Commands run from the repository root:

```text
cargo fmt --all
# passed
cargo test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support accessibility_focus_action_reveals_offscreen_wire_fields_without_changing_design_or_run_state -- --nocapture
# 1 passed (covers five input and five Apply handles across both sizes and roles)
cargo test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support accessibility_focus_action_does_not_scroll_already_visible_wire_field -- --nocapture
# 1 passed
cargo test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support
# 407 passed
cargo clippy --manifest-path prototypes/workbench-ui/Cargo.toml --all-targets --features gpui-test-support -- -D warnings
# passed
cargo build --manifest-path prototypes/workbench-ui/Cargo.toml
# passed
cargo fmt --all -- --check
# passed
git diff --check
# passed
```

## Remaining verification

The previous native run is a failure, not validation of this change. A fresh Wayland run must still issue AT-SPI `Component.grab_focus` for the offscreen Return wire initial-temperature entry at both sizes and verify that its bounds move into the visible Properties area and the accent focus border appears. No native UI was launched or manipulated during this implementation pass; desktop acceptance remains open.
