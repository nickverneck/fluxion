# Results scroll discoverability — independent source review

## Scope

Reviewed the current Results panel changes in `prototypes/workbench-ui/src/main.rs` against P2 #20 and the implementation report. This is a source/test review; the separate native Wayland review must still confirm actual wheel, Home/End, focus-ring, and two-size behavior.

## Findings

- **No scroll-math or state-isolation blocker found.** GPUI 1.25.203 `ScrollHandle::max_offset()` reports a nonnegative extent, and the documented offset becomes more negative while scrolling down. The implementation clamps to `[-max_offset, 0]`, advances in 160 logical-pixel steps, and clamps Home/End to the top/bottom. The handlers mutate only `results_scroll`; the Results wheel listener notifies the Workbench and stops propagation, keeping events out of the viewport zoom handler.
- **Focus and anchor wiring is coherent.** Results/Viewport tab indices are 31/30, followed in reverse order by tolerance Apply/relative/absolute at 29/28/27. The focused Results tab handles Home/End and advertises those keys through its accessible description. The two tolerance inputs and Apply action each carry `ScrollAnchor::for_handle` for the Results scroll container and retain visible focus styling. The pointer Up/Down shortcuts are bounded, visually muted at edges, and expose button names/descriptions plus the existing AccessKit disabled-state mapping; they do not add sequential Tab stops.
- **Test coverage passes but is mostly pure.** Offset bounds, position categories, Home/End mapping, edge offsets, and reverse tab indices are tested. The tests do not exercise GPUI key delivery or focus-driven anchor movement; the pending Wayland review should cover those runtime paths.
- **Minor accessibility/discoverability follow-up:** the pinned visible cue currently says “Results · scroll for ledger and tolerance,” but does not show Home/End. Those shortcuts appear only in the Results tab's accessible description, so sighted keyboard users may not discover the direct edge jumps. The `results-scroll-position` element currently exposes only its child text (`top`, `middle`, etc.) and an element ID; it has no explicit status role or accessible name. Add visible shortcut guidance and a named status label (and decide whether a live announcement is appropriate) before considering the cue fully accessible.

## Validation run

- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml results_ -- --nocapture` — 12 passed, including 4 Results-specific cases.
- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml reverse_tab_from_results_view_reaches_anchored_tolerance_controls -- --nocapture` — 1 passed.
- `cargo fmt --manifest-path prototypes/workbench-ui/Cargo.toml -- --check` — passed.
- `cargo clippy --manifest-path prototypes/workbench-ui/Cargo.toml --all-targets -- -D warnings` — passed.
- `git diff --check` — passed.

## Review status

No correctness blocker was found in offset math, wheel isolation, or state ownership. The two initial presentation observations were addressed in the follow-up below; two-size live UX validation remains pending.

## Follow-up review

After the initial review, the visible cue now reads `Results · Home: plots · End: ledger + tolerance`, and a regression asserts the compact hint includes both key destinations and fits its 50-character bound. The position text now has a named `Group` (`Results scroll position: top/middle/bottom`) instead of being only an ID-tagged child. This resolves the missing-name concern. It is intentionally not a live region; the position changes during wheel motion, so announcing every intermediate state could be noisy. A screen reader can inspect the named group, but spoken update behavior was not verified here and remains within the broader accessibility review.

Rechecked the updated code with:

- `cargo fmt --manifest-path prototypes/workbench-ui/Cargo.toml -- --check` — passed.
- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml results_scroll -- --nocapture` — 3 passed.
- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml results_home_and_end -- --nocapture` — 2 passed.
- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml reverse_tab_from_results_view_reaches_anchored_tolerance_controls -- --nocapture` — 1 passed.
- `git diff --check` — passed.

The visible shortcut discoverability concern is resolved in source. No new source blocker found; native Wayland validation at 1000×700 and 1256×756 is still required.
