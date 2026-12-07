# Compact Properties cue refinement — source review

**Result: pass; no source blocker found.** The diff was reviewed between `/tmp/electrocad-p2-47-worktree` (`codex/p2-47-compact-overflow`) and `/tmp/electrocad-p2-47-cue-refinement` (`codex/p2-47-cue-refinement`). Both branch refs point at `83c17c5`; the refinement is an uncommitted worktree diff. The diff adds the compact-title helper, changes only the Properties heading cue and its tests, and updates the backlog. No simulation, project-model, run, or camera implementation was changed.

## Findings

- **Pass — compact labels and complete role names.** At an inspector width of 210 px or less, the visual titles are `Outbound` and `Return`; at wider widths the helper returns the full role title. The title's AccessKit label still comes from `selected.title()`, so it remains `Outbound wire` or `Return wire` when the visible text is shortened. See `prototypes/workbench-ui/src/main.rs:770-780` and `18599-18629`. The threshold matches the actual 210 px compact / 282 px wide inspector widths at `10911-10915`.

- **Pass — cue text fits beside the title and controls at compact width.** The compact cue strings are exactly `↓ More`, `↕ More`, and `↑ More`; the wide inspector retains the glyph cue. They are placed inline in the existing heading row at `723-729` and `18631-18650`. The layout test exercises all four selected roles at both 1000×700 and 1256×756, checks that the rendered title is not ellipsized, and checks non-overlap in title → cue → controls order at `30282-30379`. At 1000 px, the layout selects the 210 px compact inspector and therefore the textual cue; at 1256 px it selects the 282 px wide inspector.

- **Pass — no extra Properties row or panel-height allocation.** The refinement leaves the existing fixed heading column and scroll body structure in place: the heading remains `flex_none`, the body remains `flex_1` with `min_h(0)`, and the cue adds no row. Compare the baseline structure in `codex/p2-47-compact-overflow` with `prototypes/workbench-ui/src/main.rs:21407-21450`. The layout test also checks that the heading remains above the scrolling body at both sizes (`30373-30379`).

- **Pass — cue state follows measured offset and boundaries.** The helper clamps overscroll, treats at most 1 px as layout residue, and maps top/middle/bottom to below/both/above (`753-768`). Unit tests cover all three states, overscroll, and the tolerance (`27685-27724`). Properties recalculates from the scroll handle after child prepaint and schedules a redraw only if the cue changes (`21432-21441`); resize clears stale cue state before new geometry is measured (`10893-10904`). The routing test checks the initial below state, a changed direction after scrolling, and the cue staying pinned outside the scrolling body at both target sizes (`41248-41290`).

- **Pass — one full accessible direction instruction.** Relative to the compact-overflow base, the refinement removes the duplicate heading `aria_description`. The remaining cue is an AccessKit Note with one full-word `aria_label` (`18602-18611`, `18631-18646`). The TestPlatform tree check requires exactly one `More properties below; scroll downward.` entry when a tree is available (`41279-41284`). The cue's top/middle/bottom accessible strings are covered by unit tests (`27725-27743`). The full selected title remains available independently as noted above.

- **Pass — interaction does not mutate design or simulation state.** The diff contains no model/project/run/camera mutation. The wheel-routing test additionally asserts unchanged camera, selection, configuration, project revision/name, results visibility/summary, and run status after Properties scrolling (`41302-41320`).

## Independent validation

I reran the focused TestPlatform tests from the refinement worktree:

- `selected_inspector_heading_stays_visible_while_properties_scrolls` — passed (covers 1000×700 and 1256×756).
- `scroll_wheel_events_route_only_to_their_scroll_panel_or_viewport_target` — passed (covers both target sizes and additional viewport sizes).

The second test reported `NoDevice` for the fake TestPlatform wgpu viewport and correctly suppresses viewport camera input in that environment. The Properties-scroll state-preservation assertions passed. The implementation report records the full 402-test suite, strict Clippy, release build, format, and diff checks as passing; I did not rerun those full commands in this source-review pass.

## Non-blocker / remaining evidence

The source and TestPlatform layout checks pass. A fresh native Wayland review of the textual cue's first-time readability at 1000×700 and 1256×756, and actual platform screen-reader announcements, remain unverified by this source review. Keep the native critique and AT-SPI limitations recorded in the backlog; this report does not claim those checks passed.
