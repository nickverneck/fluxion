# Library overflow cue implementation

**Date:** 2026-12-04
**Scope:** P2 #8 nested Library overflow discoverability follow-up.

## Change

The Workbench now displays `More below · scroll or Tab` above the Library scroll viewport when the measured Library scroll range exceeds 1 logical pixel. The note is outside the scroll viewport, has an AccessKit `Note` role and full browsing instruction, and does not add a keyboard focus stop.

The range is read after prepaint, when GPUI has calculated `ScrollHandle::max_offset`. The UI is notified only when cue visibility changes. Visibility is cleared when switching sidebar tabs or changing window size, then recalculated after the new layout, so the cue cannot retain a stale overflow result.

## Validation

The focused TestPlatform regression verifies the cue at 1000×700 and 1256×756, its absence at 1256×3000, its position above the Library scroll panel, its accessible label, and preservation of selection, camera, model, project revision/name, results, and viewport error.

The existing scroll-routing regression also passes with the Library active: at 1000×700 and 1256×756 the Library offset moves −64 px within its bounds, while Design/Properties offsets, camera, selection, model, project, results, and viewport listener state remain unchanged. Existing native keyboard-focus evidence showed the lower Library content at both sizes; see the [Wayland reachability report](report.md).

Commands and results:

- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support library_overflow_cue_tracks_actual_scroll_range_without_changing_design_state -- --nocapture` — 1 passed, 0 failed.
- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support scroll_wheel_events_route_only_to_their_scroll_panel_or_viewport_target -- --nocapture` — 1 passed, 0 failed.
- `cargo fmt --manifest-path prototypes/workbench-ui/Cargo.toml -- --check` — passed.
- `cargo clippy --manifest-path prototypes/workbench-ui/Cargo.toml --all-targets --features gpui-test-support -- -D warnings` — passed.
- `git diff --check` — passed.

## Limits

TestPlatform verifies layout, accessibility metadata, scroll-range state, and preservation of application state. It has no native pointer device. Physical mouse/trackpad delivery and native wheel scrolling remain open under P2 #8; this change does not claim that wheel scrolling fails or that physical input was validated.

See the independent [source review](overflow-cue-review.md).
