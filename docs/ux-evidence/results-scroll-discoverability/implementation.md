# Results scroll discoverability implementation

## Behavior

The Results view now keeps the visible cue `Results · Home: plots · End: ledger + tolerance` and a scroll-position label above its scroll region. The position changes among `all visible`, `top`, `middle`, and `bottom`; its accessible Group name includes the current position. It is deliberately not a live Status region, because announcing every wheel notch would be noisy. Fixed 24 px Up/Down buttons move the Results content by at most 160 logical pixels and become visibly muted and accessibly unavailable at their boundaries. Wheel events remain scoped to Results and request a Workbench redraw so the pinned position label follows the scroll offset.

The selected Results tab supports Home to return to the plot/header origin and End to reach the final energy/tolerance content. Both the pinned visible cue and the Results tab's accessible description state these shortcuts. Home/End are handled only when the Results tab is the captured event target and Results is still selected, so an unselected tab cannot scroll hidden Results content. Shift+Tab from Results reaches Viewport; the next Shift+Tab explicitly moves the Results scroll handle to its bottom before focus moves to Apply. Further Shift+Tabs reach Relative and Absolute while the tolerance panel stays in view. Forward Tab moves Results to the bottom before focus enters Absolute from Cancel, or from Single Step when Cancel is unavailable. If Cancel is available, it remains the next focus stop after Single Step and reveal happens on the following Tab. Focus subscriptions on Absolute, Relative, and Apply provide a final reveal when other disabled or omitted controls are skipped from the tab sequence; they scroll only while Results is selected. These explicit transitions are required because GPUI's `ScrollAnchor` records the scroll origin but does not itself reveal a focused control; tolerance controls do not rely on `.anchor_scroll(...)`. Navigation changes only the Results `ScrollHandle`; it does not change the simulation snapshot, assessment inputs, or viewport camera.

## Automated validation

Tests cover bounded 160 px stepping, both offset boundaries, out-of-range offset clamping, all four position labels, the explicit accessible position name, concise visible Home/End copy, Home/End key mapping, selected/unselected Results Home/End gating, top/bottom edge offsets, both keyboard focus paths, reveal on focus for all tolerance controls, enabled and unavailable Cancel tab orders, and no extra scroll transition while traversing the remaining tolerance controls. The reveal helper is enabled only while Results is selected and returns only a Results scroll edge; viewport camera and simulation state remain outside this navigation path.

Commands run from the repository root:

```sh
cargo fmt --manifest-path prototypes/workbench-ui/Cargo.toml
cargo test --manifest-path prototypes/workbench-ui/Cargo.toml results_keyboard_paths_reveal_tolerance_controls_before_focus_moves -- --nocapture
cargo test --manifest-path prototypes/workbench-ui/Cargo.toml focusing_any_tolerance_control_reveals_results_even_when_predecessors_are_skipped -- --nocapture
cargo test --manifest-path prototypes/workbench-ui/Cargo.toml --no-fail-fast
cargo clippy --manifest-path prototypes/workbench-ui/Cargo.toml --all-targets -- -D warnings
cargo build --manifest-path prototypes/workbench-ui/Cargo.toml
cargo fmt --manifest-path prototypes/workbench-ui/Cargo.toml -- --check
git diff --check
```

Results: focus-path, tolerance-focus fallback, and selected/unselected Home/End tests passed (each 1 passed, 209 filtered out); all 210 prototype tests passed; strict Clippy, build, formatting check, and `git diff --check` passed.

## Review status and limits

This report records source implementation and automated tests. Fresh native Wayland review at 1000×700 and 1256×756 remains pending. It must verify the pinned row fits, wheel and pointer controls affect only Results, Home/End work from the focused Results tab, and both reverse and forward focus paths reveal the tolerance controls with visible focus. Screen-reader speech is outside this implementation validation.
