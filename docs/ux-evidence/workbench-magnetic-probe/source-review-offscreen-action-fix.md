# Workbench magnetic probe source review: offscreen action fix

Review date: 2026-12-05  
Scope: independent review of the Results magnetic-probe AccessKit Click fix in the current shared source. This report supersedes the earlier magnetic-probe source reviews for this source snapshot. No production code or backlog entry was changed during this review.

## Findings

No source-level blocker was found in the focus and reveal path. Closing the reported offscreen AT-SPI defect still requires a fresh native Wayland retest of the actual AccessKit action at both reviewed viewport sizes.

- `ResultsA11yScrollTarget` keeps a `ScrollHandle` and the latest captured target bounds. The three coordinate fields each capture their input child's bounds in the coordinate row prepaint callback. Each direction group captures the two radio children after its route label, so the mapping covers all four radios (`prototypes/workbench-ui/src/main.rs:2317–2357`, `20022–20048`, `20079–20109`). These callbacks are part of normal prepaint and update the bounds after scrolling and resizing; the target is therefore the painted rectangle in the current Results content frame, rather than a persistent accessibility-tree rectangle.
- The captured rectangles and `ScrollHandle::bounds()` are in window-space after the scroll container's current element offset is applied. The reveal helper moves only the vertical Results offset, retains a 4 px viewport inset, and clamps to `[-max_offset.y, 0]` (`main.rs:2558–2575`). `ScrollHandle::set_offset` documents a negative offset as scrolling down. A successful change schedules another frame so focus styling and refreshed bounds paint. If no bounds were captured or the target is already within the reveal gutter, the helper does not change the offset.
- Coordinate Click actions focus the requested `FocusHandle` and reveal the matching target. Radio Click actions select the requested route direction, update roving focus, then reveal its own radio. The explicit handlers are attached to every coordinate and radio node (`main.rs:19864–19872`, `19977–19992`). GPUI's pinned action dispatcher invokes a matching registered action listener and returns before its generic Click-to-mouse fallback; thus these callbacks are intended to bypass the stale-bounds mouse dispatch that caused the original incident.
- Pointer and keyboard handling remains available: coordinate editing still supports the existing custom key input path, and radios keep pointer selection, Left/Right selection, Space activation, and Tab navigation (`main.rs:19864–19889`, `19977–20015`). Selecting a radio changes only that route's explicit direction and does not touch the energy-display unit.
- The new TestPlatform regression scrolls Results to its bottom, checks each of the three coordinates and four radios starts outside the viewport, invokes the extracted focus/reveal helpers, and asserts that each target becomes fully visible and focused. It checks each radio's selected state and verifies the energy unit remains J, guarding the original X-to-Wh side effect at helper level (`main.rs:27371–27515`).
- **Test limitation:** the regression calls `focus_magnetic_probe_coordinate_for_a11y` and `activate_magnetic_probe_direction_for_a11y` directly. The pinned TestPlatform API exposes no public AccessKit `ActionRequest` injection, so this test does not execute the registered `.on_a11y_action(Action::Click, ...)` callback or prove that a native Click avoids GPUI's fallback. The title's “accessibility activation” describes the exercised helper path more broadly than the test can verify. Actual AT-SPI Click, focus, viewport movement, and no-Wh behavior need live confirmation before item 35 is marked complete.
- The prior Along/Against description correction remains intact: descriptions map Along to “along” and Against to “opposite to” for both routes, with a unit test for all four combinations and an optional TestPlatform tree assertion (`main.rs:19758–19812`, `27286–27303`).
- Successful project replacement clears both route directions and the preview cache, advances project and geometry revisions, and keeps probe coordinates. The replacement-project TestPlatform case verifies the directions reset and waits for the preview to report `DirectionsRequired` (`main.rs:7074–7084`, `27518–27600`). Failed project loading returns before the project commit closure; the error path only sets the error/notice state, so it does not reset the active probe directions or cache (`main.rs:7066–7120`, `8853–8861`).
- Preview invalidation still keys on project/geometry revisions, run ID, selected report sample and its time/current, coordinates, route directions, and geometry availability (`main.rs:6317–6344`). Saved route geometry edits increment the geometry revision; the screen reader fix does not alter field sampling or energy accounting.

## Validation

Commands independently run from the repository root:

| Command | Result |
|---|---|
| `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml --quiet` | Passed: 304 tests |
| `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support --quiet` | Passed: 345 tests |
| `cargo clippy --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support --all-targets -- -D warnings` | Passed |
| `cargo check --manifest-path prototypes/workbench-ui/Cargo.toml --all-targets` | Passed |
| `cargo check --manifest-path prototypes/workbench-ui/Cargo.toml --all-targets --features gpui-test-support` | Passed |
| `cargo fmt --manifest-path prototypes/workbench-ui/Cargo.toml --all -- --check` | Passed |
| `git diff --check` | Passed |

## Remaining verification

Run a fresh native Wayland accessibility review against the built application at 1000×700 and 1256×756. Starting from Results scrolled to the bottom, invoke AT-SPI `Action.Click` on X and each offscreen direction radio. Verify the requested coordinate/radio receives focus and is revealed, the selected route value changes only for a radio action, and the pinned Wh selector remains untouched. Also verify the four current-direction descriptions are still correct. Keep backlog item 35 open until this live action test passes; TestPlatform alone does not establish platform dispatch behavior.

This is an accessibility and source review only. The magnetic field remains the analytical steady-current, ideal-filament preview documented by the earlier reports.
