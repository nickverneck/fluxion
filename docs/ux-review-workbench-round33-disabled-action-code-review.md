# Simulation action disabled semantics — independent code review

Date: 2026-11-30

## Findings

No blocker was found in the GPUI implementation path. Pinned Bite GPUI
1.25.203 creates an AccessKit node for the explicit `Role::Button`; its
`a11y_synthetic_children` callback runs with that element's node on the stack,
and `parent_node()` returns that node for mutation. The callback adds no
synthetic child, so the disabled state applies to the existing action button.
The helper sets and clears the AccessKit disabled bit, and the enabled-only
builder branch preserves the current focus order and activation behavior.

The pinned Linux AT-SPI mapping has a limitation that prevents claiming that
Linux assistive technology receives the disabled state. In
`accesskit_atspi_common` 0.19.1, state construction sets `ReadOnly` when a role
supports read-only state and is read-only or disabled; otherwise it sets
`Enabled|Sensitive`. `Role::Button` is not in AccessKit Consumer 0.38.0's
read-only-supported role list. From this source logic, a disabled Button
appears likely to map as `Enabled|Sensitive` in AT-SPI. This is a source-level
inference, not a live AT-SPI observation. The direct AccessKit node is disabled,
but a live tree query is required before asserting what Linux exposes. No
screen-reader announcement was tested.

The accessible name still adds “unavailable” when disabled. This preserves the
existing text cue even if the Linux bridge drops the state; whether that phrase
duplicates a screen-reader state announcement remains unverified.

## Validation

- `cargo +1.97.1 test --manifest-path prototypes/workbench-ui/Cargo.toml --quiet` — 101 passed.
- `cargo +1.97.1 clippy --manifest-path prototypes/workbench-ui/Cargo.toml --all-targets -- -D warnings` — passed.

Keep P1 #11 open. This review validates the GPUI/AccessKit node mutation and
identifies a likely AT-SPI mapping limitation; it does not validate Linux
screen-reader semantics.
