# Symbolic route attachment editor implementation

**Status:** Implemented and independently reviewed
**Backlog:** P1 #44
**Scope:** Workbench authoring for the existing V5 symbolic route-attachment metadata

## Behavior

Selecting an outbound or return wire shows a **Symbolic route attachments** card
in Properties. Each saved route endpoint (Start and End) displays its current
association or “No symbolic association.” Associate/Change opens an explicit
chooser for Battery positive, Battery negative, Load A, or Load B. Choosing a
terminal saves the complete candidate immediately. Remove deletes only that
endpoint’s association; Cancel closes the chooser without changing saved data.
Partial attachment lists remain valid.

Projects without saved conductor routes show that route metadata cannot be
edited until a route is saved. The editor does not offer actions for Battery or
Load selection.

The visible copy and accessible descriptions identify these as symbolic
associations. They state that an association does not establish physical
contact, electrical connectivity, a netlist, or current direction. No endpoint
or terminal coordinates are inspected. The editor does not alter geometry,
rendering, or simulation behavior.

## State and validation

An edit constructs a replacement attachment list and validates the complete
candidate through `Project::with_route_attachments` before updating Workbench
state. Duplicate endpoint or terminal assignments therefore fail atomically;
the prior list stays intact and an error is surfaced in the inspector. Saved
changes participate in the existing project dirty-state baseline and V5
serialization.

The chooser holds only an endpoint selection, not an unapplied metadata draft.
Cancel and switching component selection cannot drop or rewrite a saved
association. Project Open clears the chooser after a successful load. Attachment
edits leave component IDs, route geometry, terminal locations, the selected
role, camera, simulation result, energy ledger, report history, and simulation
visibility unchanged.

## Validation

- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support route_attachment`: 5 passed.
- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support`: 396 passed.
- `cargo clippy --manifest-path prototypes/workbench-ui/Cargo.toml --all-targets --features gpui-test-support -- -D warnings`: passed.
- `cargo check --manifest-path prototypes/workbench-ui/Cargo.toml --all-targets`: passed.
- `cargo build --manifest-path prototypes/workbench-ui/Cargo.toml`: passed.
- `cargo fmt --manifest-path prototypes/workbench-ui/Cargo.toml`: passed.
- `git diff --check`: passed.

TestPlatform covers the route-attachment section and chooser at 1000×700 and
1256×756, no-route behavior, add/change/remove candidate semantics, duplicate
rollback, project dirty state, V5 file round-trip, and preservation of camera,
geometry, terminal locations, result ledger, reports, run status, and result
visibility. It also checks that compact validation errors are scrolled into
view. This TestPlatform build does not expose an AccessKit tree. Native
Wayland testing confirmed the visible labels, focus order, action reachability,
and AT-SPI state at both target sizes; findings from the first review were
fixed and retested. See the [final source review](compact-fix-source-review.md),
[initial Wayland report](wayland-critic/report.md), and [compact-fix Wayland
retest](compact-fix-wayland-review/report.md).

## Limits

This UI stores symbolic metadata only. The project model remains authoritative
for validation. No electrical connection or solver topology is created, and no
physical contact is inferred.
