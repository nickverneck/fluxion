# Battery voltage focus reveal — independent code review

Date: 2026-11-30

## Findings

Independent review of the item 34 source diff found no blockers. The Battery
editor records input and Apply bounds separately. GPUI's row prepaint callback
captures child bounds after the parent scroll offset is applied, and
`ScrollHandle` uses negative offsets when scrolling down; the reveal helper
compares these coordinates consistently and moves in the correct direction.
It preserves the offset for controls already inside the 4 px inset, applies
minimal movement for clipped controls, and clamps to the available scroll
range.

Tab and Shift+Tab reveal the adjacent Battery stop while the first and last
Battery stops defer to normal focus traversal. The Apply key handler only
intercepts Tab. The change does not alter Apply activation, draft handling,
selection, or simulation-model behavior. Input and Apply bounds use the
expected row child indices. No source changes were made during this review.

## Validation

- `cargo +1.97.1 test --manifest-path prototypes/workbench-ui/Cargo.toml --quiet` — 99 passed.
- `cargo +1.97.1 clippy --manifest-path prototypes/workbench-ui/Cargo.toml --all-targets --quiet -- -D warnings` — passed.
- `cargo +1.97.1 fmt --all -- --check` — passed.
- `cargo +1.97.1 test --manifest-path Cargo.toml --quiet` — 82 passed across workspace test binaries.

Native UI verification was not repeated as part of this code-only review. The
implementation report contains the Wayland evidence.
