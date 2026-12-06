# P1 #44 symbolic route attachment editor — source review

**Result:** No blocking source or state-integrity issue found. Native Wayland
review remains pending.

## Review

- The edit helper builds a replacement attachment vector and validates it as a
  complete project through `project_from_workbench_design`, which uses
  `Project::with_route_attachments`. Existing endpoint and terminal uniqueness
  rules remain authoritative. Invalid duplicate assignments return an error
  before Workbench state changes; removals and additions follow the same
  validation path.
- Only saved outbound or return routes can be edited. The helper rejects
  battery/load selection and projects without routes. `ProjectGeometry`
  represents both routes, so a present geometry value covers the selected
  conductor route.
- A successful edit replaces only `route_attachments`. The candidate reuses
  the existing model inputs, geometry, component IDs, project name, and
  terminal locations. The event handlers do not alter selection, camera,
  report history, results, energy ledger, or simulation visibility. Both the
  helper and entry points reject edits while a simulation worker is active.
- Route-attachment metadata participates in the existing dirty-state
  comparison. V5 project construction and serialization carry the updated list
  while preserving its authored order. No scene, field, or solver calculation
  consumes the association.
- Labels and accessible descriptions consistently call the data symbolic
  metadata and state that it does not establish physical contact, electrical
  connectivity, a netlist, or current direction. The source contains no
  coordinate comparison or inferred assignment.
- The added unit/TestPlatform coverage checks add/change/remove, duplicate
  rollback, non-wire/no-route rejection, compact error reveal, dirty state,
  file serialization, and preservation of geometry, terminal locations,
  camera, result, ledger, report count, run status, and result visibility.
  The implementation report records 396/396 passing TestPlatform tests plus
  strict Clippy, all-target check, build, formatting, and diff checks. I
  inspected that evidence but did not rerun those commands.

## Follow-up observations

1. **Low — role-scoped status cleanup.** `route_attachment_notice` and
   `route_attachment_error` are shared Workbench fields. After a successful
   Outbound edit or a validation error, selecting Return can display the old
   message in the Return card until another attachment action clears it. Clear
   or scope these messages when selection changes so feedback cannot be read
   as applying to the newly selected wire.
2. **Coverage note — UI Save/Open path.** The new round-trip regression
   assembles a candidate with the shared project builder and invokes
   `save_project_file`/`load_project_file` directly; it does not activate the
   Workbench Save/Open controls or check the post-save baseline through those
   actions. The serialized data path is sound by inspection, but the native
   reviewer should exercise the actual Save/Open flow as part of the requested
   review.

The TestPlatform build does not expose the native AccessKit/AT-SPI tree. I did
not assess native focus rings, keyboard traversal, or screen-reader output.
