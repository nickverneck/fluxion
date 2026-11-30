# Round 40 project dirty-state implementation

Date: 2026-11-30

## Change

The built-in demonstration design now starts with an in-memory comparison baseline and no persisted file path. The header and project panel therefore show `NEW PROJECT` and `New`/`New project` before edits. Design or name changes show `UNSAVED CHANGES` and `Unsaved changes`/`Unsaved`; successful Save or Open records both the comparison baseline and persisted path and shows `SAVED PROJECT` and `Saved` until the next edit.

The comparison fields are named `project_baseline_config` and `project_baseline_name` to distinguish them from persistence state. Save labels use `project_saved_path`. Open still requests replacement confirmation when the active design differs from its current baseline.

Unit tests cover the fresh, edited, saved, reopened, and post-open edited label rules, plus the unavailable-model label. A fresh code review found no blocker; it noted that the unit test simulates the persisted-path updates rather than invoking the Workbench handlers. A subsequent independent native Wayland retest exercised the actual edit, Save, edit-after-Save, Open confirmation, Replace, and reopened transitions. New/Unsaved were verified at 1000×700 and 1256×756; Save/Open at 1256×756; the reopened Saved state persisted after resizing to 1000×700. See the [round-40 UX retest](ux-review-workbench-round40-dirty-state-ux-retest.md) and its [captures](ux-evidence/workbench-round40/).

## Validation

- `cargo test --workspace`: passed (82 tests).
- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml`: passed (105 tests).
- Strict Clippy with all targets/features and `-D warnings`: passed for both workspaces.
- `cargo check` with all targets/features: passed for both workspaces.
- `cargo fmt --check` and `git diff --check`: passed for both formatting scopes and the current diff.

The implementation pass itself did not open a graphical workspace; the independent live retest is recorded separately.
