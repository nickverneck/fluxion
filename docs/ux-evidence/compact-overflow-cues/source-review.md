# Compact overflow cues: independent source review

## Scope

Reviewed branch `codex/p2-47-compact-overflow` at the implementation handoff in `/tmp/electrocad-p2-47-worktree`, including the complete `prototypes/workbench-ui/src/main.rs` diff, P2 #47 backlog update, implementation report, and recorded final TestPlatform suite log. This is a source review only; it does not establish native Wayland pointer, keyboard, or screen-reader behavior.

## Findings

**No source-level blocker found.** The change adds no dependencies and does not alter project, simulation, renderer, or physical-model state.

- `scroll_content_cue` at `main.rs:753-766` clamps the signed scroll offset to `[−max_offset, 0]`, treats a measured range of 1 logical pixel or less as no overflow, and reports the remaining direction above, below, or both. The exact 1 px boundary and overscroll clamps are covered at `main.rs:27666-27721`.
- Both state values are view-only `Rc<Cell<ScrollContentCue>>` fields. The Design and Properties scroll containers measure offset/range after child prepaint and request a redraw only when the direction changes (`main.rs:11088-11114` and `main.rs:21373-21434`). This lets the first post-layout frame refresh both the cue and existing scroll-button enabled state without writing design or run data. Resize clears stale values before the new range is measured (`main.rs:10881-10889`); leaving Design clears its hierarchy cue, and returning recomputes it after the existing selected-row reveal (`main.rs:8238-8258`). The sidebar measurement callback is gated by the active Design or Library tab; the Properties measurement callback runs with the always-visible inspector.
- The hierarchy cue remains in its existing pinned row (`main.rs:10984-11027`). The Properties marker is a 12 px sibling inside the selected-title group (`main.rs:18585-18637`), so it does not add a row or reduce the scrolling editor viewport height. The existing title-fit regression checks intrinsic title width and scroll-control separation for all four roles at both 1000×700 and 1256×756 (`main.rs:30228-30363`).
- The active hierarchy cue and Properties glyph each carry a full `Role::Note` accessible name; unit and TestPlatform assertions check the wording (`main.rs:722-750`, `27699-27721`, `41020-41055`, `41208-41239`). Existing focus-reveal behavior and the 24 px scroll buttons remain in place. The routing regression verifies bounded offsets, independent panel routing, cue movement, and unchanged camera, selection, model, project revision/name, and run summary/status at 1000×700 and 1256×756. It also checks the no-overflow hierarchy case at 1256×1100 (`main.rs:40983-41326`).
- The full test output at `/tmp/electrocad-p2-47-tests.log` records 401 passed, 0 failed. The implementation report records the focused scroll tests, strict Clippy, format check, release build, and diff check as passing. Native interaction acceptance is correctly left open in both the report and backlog.

## Follow-up note

The Properties overflow instruction is present both as the selected heading group's `aria_description` and as the child Note's `aria_label` (`main.rs:18591-18632`). This is a **non-blocking accessibility note**: a screen reader might announce the same direction twice. The assigned native Wayland critic should inspect the accessibility tree/speech if available; otherwise consider retaining one announcement source.

## Conclusion

Source and automated coverage are adequate for the implementation branch. Keep P2 #47 open until the fresh native Wayland walkthrough confirms the compact glyph is visually discoverable and the required hierarchy and wire-property paths are reachable by pointer and keyboard at both sizes.
