# V5 terminal-location editor implementation

## Scope

This Workbench slice adds explicit Properties editing for Battery positive/negative and Load A/B terminal-location point symbols. It reuses `TerminalRef`, `TerminalLocation`, `Point3::from_meters`, and `Project::with_terminal_locations`. No project-schema change or simulation-engine dependency was added.

One terminal editor is visible at a time. Absent locations open with blank X/Y/Z drafts; saved locations use shortest-round-trip f64 strings. Apply parses all three finite SI metre coordinates, builds and validates a complete candidate Project, and only then installs the candidate locations. Remove is explicit and available only for a saved location. Cancel discards the draft. Invalid coordinates retain the draft and show an error; unchanged candidates do not mark the project dirty. A dirty draft blocks a different terminal/component selection, deferred viewport-role selection, Open, Save, and Save As until Apply or Cancel. Apply and Remove are unavailable while a simulation worker is active.

Successful edits update the dirty-state baseline comparison and refresh whole-project fit bounds. If the camera was already fitted, the view remains fitted; local camera inspection is preserved while updated whole-project bounds become active for Fit. Removing the final anchor from a geometry-free V5 project restores the V1 illustrative camera fallback. Remaining anchors continue to select the project-space marker view. Terminal coordinates remain point symbols only: no size, pose, surface contact, electrical connectivity, current direction, simulation model input, result, energy ledger, or history is inferred or changed.

## Focused automated coverage

The TestPlatform suite covers:

- Add, edit, remove, no-op, and Save/reopen round trips.
- Blank drafts for an absent anchor and round-trip precision for an existing anchor.
- Empty, malformed, NaN, positive/negative infinity, and overflow-to-infinity coordinate rejection.
- Preservation of component IDs, project geometry, route attachments, and unrelated locations.
- Retained completed result reports, energy ledger, run identity, and result selection through successful and invalid edits.
- Active-run Apply/Remove rejection.
- Dirty draft protection for another terminal, hierarchy role, deferred viewport role, Open, and Save; Cancel restores navigation.
- Fitted-view refresh, local camera preservation, anchor-only display while any locations remain, and last-marker geometry-free fallback.
- X focus and editor/control bounds within Properties at 1000×700 and 1256×756.
- Shared accessible-name/unit and point-symbol disclaimer builders.

The TestPlatform backend has no active AccessKit adapter, so `debug_a11y_tree_json()` is unavailable there. Accessible strings are covered through the same helpers consumed by the UI, and native AT-SPI/Wayland exposure and keyboard traversal remain for the fresh UX review.

## Validation

Run from the repository root:

```sh
cargo +1.97.1 test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support terminal_location -- --nocapture
cargo +1.97.1 test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support geometry_free_v5_uses_saved_anchors_until_the_last_marker_is_removed -- --nocapture
```

Final validation on the implementation tree:

- `cargo +1.97.1 test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support` — 390 passed, 0 failed.
- `cargo +1.97.1 clippy --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support --all-targets -- -D warnings` — passed.
- `cargo +1.97.1 check --manifest-path prototypes/workbench-ui/Cargo.toml --all-targets` — passed.
- `cargo +1.97.1 build --manifest-path prototypes/workbench-ui/Cargo.toml` — passed.
- `cargo +1.97.1 fmt --manifest-path prototypes/workbench-ui/Cargo.toml -- --check` — passed.
- `git diff --check` — passed.

The default Myers diff pairs some pre-existing tests with newly inserted tests, making its line count misleading. A histogram/patience diff shows the scoped Workbench change as 1,790 additions and 24 deletions; unchanged test modules were verified byte-for-byte against HEAD. The final workspace passes the manifest-level formatter check. The feature-gated TestPlatform binary is intentionally excluded from ordinary/release builds. Fresh independent source and native Wayland UX reviews are pending.

## Known limits and review points

- The coordinate editor changes only the four existing named Battery/Load terminal slots. It does not provide arbitrary components, transforms, bodies, terminals, or geometry.
- TestPlatform verifies logical focus and scroll bounds, not native rendered text, AT-SPI action semantics, or compositor input.
- Extremely large finite SI values can pass the project model's finite-coordinate checks but may exceed viewport display conversion limits. The viewport reports unrepresentable scenes; native review should examine the visible error/recovery behavior for this editor path.
- Project Save/Open persists design inputs and anchor metadata, not evolving simulation state, reports, or history.
