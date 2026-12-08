# Saved terminal-anchor route measurement

## Scope

Implemented on top of `51f7828 Measure saved route points to coordinates`. This is a view-only extension to the Workbench route inspector. It measures the currently selected saved route vertex to one explicitly persisted component-terminal anchor from `Project::terminal_locations()`.

The target mode cycle is Same route → Other route → XYZ coordinate → Saved terminal → Same route. The terminal selector cycles through only the saved entries, in their persisted order. Project validation currently limits these entries to the four fixed IDs: Battery positive, Battery negative, Load A, and Load B. With no saved anchors, the mode shows “No saved terminal anchors”; Measure reports the target as unavailable, and the route and XYZ modes remain available.

The measurement resolves the chosen saved terminal entry by ID and passes its stored `Point3` to the checked f64 SI `Point3::distance_to` implementation. It reports a straight-line separation only. It does not consult route attachments, synthesize a terminal coordinate, infer contact or electrical connectivity, or compute a route path. A non-finite or unrepresentable distance is reported as unavailable. No project, simulation, run, or energy-ledger state is changed.

The selected terminal ID and stored point are part of the feedback context, in addition to the project revision, source role/point, and target mode. Cycling the selector clears feedback immediately; an ID, saved coordinate, source, or project change also hides stale feedback. The selector has an accessible name and saved-anchor point description and is reachable by pointer, keyboard activation, and Tab. The visible result retains a compact contact/connectivity caveat, with the accessible description providing full-precision SI coordinates and scope.

## Validation

Automated coverage includes:

- A route vertex at the origin measured to an explicit saved anchor at `(3, 4, 12) m`, yielding exactly `13 m` with no centerline distance.
- No-anchor resolution and an explicit unavailable UI result without inferring an anchor.
- Overflow from opposite near-maximum f64 coordinates, reported as `UnrepresentableDistance`.
- Feedback invalidation when the selected terminal ID or saved anchor position changes.
- At both `1000×700` and `1256×756`: pointer selector cycling, Space cycling, Tab from selector to Measure, Enter activation, exact 13 m feedback, and unchanged project revision/route/anchors, selected role/point, camera, run identity/status, ledger, reports, and immutable plot data.
- Empty-anchor copy and continued access to the existing route and XYZ target modes.

Final commands and results:

| Command | Result |
|---|---|
| `cargo test --features gpui-test-support --quiet` | 440 passed, 0 failed, 0 ignored, 42.81 s |
| `cargo clippy --features gpui-test-support --all-targets -- -D warnings` | Passed |
| `cargo check --features gpui-test-support --all-targets` | Passed |
| `cargo build --bin electrocad-workbench-prototype` | Passed |
| `cargo fmt --all -- --check` | Passed |
| `git diff --check` | Passed |

The initial integration run exposed the existing cross-route test's assumption of a three-mode cycle. Its expected sequence was updated to include the added empty-terminal mode, and the complete final suite passes. Fresh native Wayland review later found that one Space press advanced two terminal anchors. The focused fix report documents the correction and its additional validation.

## Review handoff

The initial source review approved the measurement implementation. Fresh native Wayland review verified measurement visibility and semantics at both supported window sizes, empty-anchor fallback, state invariance, and found P2 #57: one Space press double-cycles the saved terminal selector. The fix limits the selector's keydown path to Tab navigation and relies on GPUI's synthesized click for Enter/Space activation. The expanded TestPlatform regression checks that keydown itself does not cycle, then models one synthesized click across all four saved anchors at both sizes. Full feature-enabled tests, strict Clippy, all-target check/build, formatting, and diff checks pass. Fresh post-fix source review and native Wayland retest remain pending; P2 #57 stays open until that retest passes.
