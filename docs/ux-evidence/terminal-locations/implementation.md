# V5 terminal-location implementation report

## Delivered

Project V5 adds the required ordered `project.terminal_locations` list. Each
entry names one fixed battery/load terminal and a finite project-space SI
`Point3`. V1–V4 remain strict and migrate without inferred locations; V4 route
attachments remain independent and are preserved. Project IDs, accessors,
builders, validation, JSON output, and whole-project consumption include the
new metadata.

The Workbench carries locations through Open, dirty-state comparison, route
edits, Save, and reopen. Properties shows read-only SI coordinates for saved
locations. The viewport displays screen-sized location symbols without
physical radius. Saved routes and markers share one f64-derived origin and
normalization before f32 conversion. Fit includes marker points. Geometry-free
V5 projects with locations hide the V1 illustrative geometry and its picking;
geometry-free projects with no locations retain the V1 illustration. A
coincident anchor-only view uses the documented camera-only framing fallback
and omits the metric ruler. No terminal poses, bodies, contact, connectivity,
current direction, solver behavior, or energy behavior are inferred.

## Validation

- Project crate: 33 tests passed, including strict schema/migration,
  round-trip precision, ID remapping, validation, and simulation report/ledger
  invariance.
- Workspace: `cargo +1.97.1 test --workspace --all-targets` passed. Initial
  failures exposed CLI test fixtures that downgraded V5 JSON without removing
  the V5-only list; the V2/V3 fixture builders now remove fields invalid for
  their target schema. Production validation remains strict.
- Prototype: 381 TestPlatform tests passed, including Open → route edit → Save
  → reopen with V5 locations and route attachments preserved, plus partial and
  empty terminal-slot states at 1000×700 and 1256×756.
- Strict workspace and prototype Clippy, formatting checks, all-targets
  checks, and the prototype build passed.
- Fresh integrated source review found no blockers; see
  [source review](source-review.md).
- Fresh native Hyprland Wayland review passed the V1 fallback, V5 anchor-only,
  and V5 routed views at 1000×700 and 1256×756. Fit/Reset, the routed 1 m
  ruler, marker list names/descriptions, exact SI values, and hidden-mesh
  picking behavior were checked; see the [Wayland critique](wayland-critic.md).
- The fresh P2 #39 source review found no blockers; see the
  [partial-inspector source review](partial-inspector-source-review.md).
- A separate native Wayland P2 #39 retest checked saved and missing Load and
  Battery slots, plus a V5 project with no terminal locations, at both target
  sizes. AT-SPI names and descriptions exposed exact SI values and explicit
  absence without inferred poses; see the
  [partial-inspector review](partial-inspector-wayland.md).

## Partial-location inspector follow-up

P2 #39 is complete: Properties lists every fixed Battery and Load terminal,
shows exact SI coordinates for saved locations, and labels each missing
location without inferring a pose. Fresh native Wayland review passed partial
Load/Battery and wholly empty V5 cases at 1000×700 and 1256×756; the canvas
marker list contains saved locations only. See the [partial-inspector review](partial-inspector-wayland.md).
