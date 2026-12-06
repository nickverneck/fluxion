# Explicit project-space terminal locations

**Status:** Implemented and independently reviewed
**Scope:** V5 project metadata and a read-only render/inspection slice

## Context

V4 stores symbolic references from saved route endpoints to named component
terminals. It does not give terminals locations. A route endpoint and a terminal
reference therefore cannot establish where a component sits, whether two
objects touch, or whether a current path exists. The next bounded geometry
slice records explicitly authored terminal anchor points without turning them
into component bodies or solver connectivity.

The project already stores route coordinates as finite f64 SI points and the
route viewport computes one shared local frame in f64 before converting to f32.
Terminal anchors must use that same project coordinate frame and be included in
the same transform wherever they are drawn. Persisted values remain unchanged
by rendering.

## Decision

### Coordinate convention

`position_m` uses the project's global Cartesian frame: x, y, and z are
right-handed SI meter coordinates in the same frame and origin as saved
conductor routes. These are project/world coordinates, not screen coordinates
or component-local offsets. This schema does not designate gravity or a
vertical axis, and it does not encode a component orientation or terminal
normal.

The named location is an explicit design anchor only. It does not imply a
physical terminal surface, size, shape, or contact. The UI may draw a
camera-facing, screen-sized marker at the point, but that marker has no physical
radius and must be labeled as a location symbol.

### V5 data shape

V5 adds `project.terminal_locations` as a required ordered JSON list. Its
contents may be empty or partial. Each entry associates exactly one existing
battery or resistive-load terminal identity with one finite `electrocad_geometry::Point3`
in meters:

```rust
struct TerminalLocation {
    terminal: TerminalRef,
    position: Point3,
}
```

`TerminalRef` and `ComponentTerminalId` retain the V4 stable string names.
The list's order is preserved for deterministic serialization and authorship;
it carries no placement, connectivity, or solver ordering semantics. A
terminal can appear at most once. No default locations are supplied for any
component or terminal.

This exact record shape appears under the required `project.terminal_locations`
property in V5:

```json
{
  "terminal": {
    "component_id": "electrocad:fixed:battery:v1",
    "terminal_id": "battery_positive"
  },
  "position_m": {
    "x_m": 0.25,
    "y_m": -0.1,
    "z_m": 0.0
  }
}
```

For the fixed model, valid terminal pairs are battery positive/negative and
load A/B. Conductor instance IDs and all unknown component or terminal IDs are
invalid targets. The schema remains strict: unknown fields, missing required
V5 list properties, malformed coordinates, duplicate terminal targets, and
invalid role/terminal pairs are rejected.

`Point3::from_meters` is the boundary for raw JSON coordinates and rejects NaN
and infinity. Finite f64 coordinates that the renderer cannot normalize or
represent in f32 remain valid project data; the viewport must report a clear
rendering diagnostic and retain the exact SI values rather than clamp them.

### Migration and ownership

- Increment the project schema to V5 with a strict DTO.
- Keep V1 through V4 DTOs strict and unchanged. Migrate each with an empty
  `terminal_locations` list; never infer locations from route points,
  attachments, illustrative component meshes, or default shapes.
- V5 requires and always writes `project.terminal_locations`, including when
  empty. It also preserves the V4 `project.route_attachments` list independently.
- Project constructors and whole-project accessors must preserve both lists.
  Any convenience API that omits either list must document that loss.
- The first workbench slice is read-only: render explicit anchors and expose
  their full-precision SI coordinates in the inspector and accessibility tree.
  Editing locations in the UI, component poses, and component-body geometry
  remain follow-up work. A project may persist locations without rendering a
  fixed component body.

### Shared viewport transform and Fit

Compute one project-to-display transform from the union of saved route
vertices and explicit terminal anchor points. Find bounds, origin, and a
uniform normalization in f64, apply that same transform to routes and markers,
then convert normalized render coordinates to f32. Translation of every route
and anchor by the same finite vector must leave their relative display geometry
unchanged. Never rebase or round the saved SI coordinates.

Let `extent_m` be the largest axis span of the points in the shared frame. If
`extent_m > 0`, use it as `meters_per_display_unit` and normalize each point as
`(position_m - origin_m) / extent_m`. If the set is a single point or all
points coincide, choose `meters_per_display_unit = 1.0 m/display-unit`, place
the common point at display origin, and normalize every point to `(0, 0, 0)`.
This deterministic nonzero normalization scale exists only to make the
coordinate transform defined; it does not add a second point, geometry, or
physical extent. Do not show a metric ruler in this degenerate anchor-only
case, because the chosen scale is a display fallback.

Fit includes explicit anchor points with route points when routes are present.
For an anchor-only project, Fit uses only the explicit anchor point bounds.
Markers are screen-sized view symbols and contribute no modeled radius to
physical bounds. When those bounds have zero radius, `CameraState` uses a
fixed, representable `1.0` display-unit camera framing radius and targets the
common point at display origin. This radius belongs only to camera state: it
must not be inserted into scene bounds, marker positions, project geometry, or
any displayed physical measurement. Fit must produce a finite nonzero camera
distance while leaving all saved SI coordinates unchanged. Any other
unrepresentable f64 normalization or f32 conversion is an explicit viewport
error, not a reason to hide, move, or alter saved locations.

### Relationship to the V1 illustrative scene

The geometry-free V1 viewport uses fixed illustrative meshes in a separate
schematic f32 frame. Those mesh coordinates have no transform to the project
world SI frame and must never be aligned with, overlaid on, or used to position
terminal anchors.

- A geometry-free project with no explicit terminal locations keeps the
  existing V1 illustrative scene and its existing illustrative badge and
  picking behavior.
- A geometry-free V5 project with one or more explicit terminal locations
  switches to an anchor-only project-space scene. Hide the V1 illustrative
  meshes and their mesh picking; show only the explicitly saved terminal
  markers. Missing terminal locations remain absent. The hierarchy and
  inspector remain the role-selection path, and the inspector/accessibility
  tree expose each saved terminal reference and exact SI coordinates.
- A routed project displays saved routes and explicit terminal markers in the
  shared project-space frame, as a route-and-anchor layer. Do not add the V1
  illustrative meshes to that frame.

The anchor-only visible badge identifies `project-space terminal locations`
and says that only explicit anchor symbols are shown, with no routes or
component bodies. Its accessible scene description also says the symbols have
no modeled size and do not imply contact or connectivity. Individual
accessible marker names identify the component and terminal and expose the
full-precision unprojected x/y/z meter values. The routed layer's badge and
accessible description distinguish saved routes and explicit terminal
locations from absent component bodies and inferred contact. The geometry-free
anchor-only view has no ruler; its coordinates are inspected in the SI
properties. Hidden illustrative meshes contribute neither Fit bounds nor
rendering, depth, or picking behavior.

Route attachments remain symbolic V4 references. V5 does not compare an
attached endpoint with a terminal position, use a distance tolerance, infer
net connectivity, or assign current direction from positions.

### Explicit limits

Terminal locations add no terminal orientation or local component pose, no
component body or terminal shape, no electrical connection/net rules, no
contact or snapping tolerance, and no circuit, electromagnetic, thermal,
mechanical, report, or energy-ledger behavior. A visible marker is not evidence
of contact or physical geometry. The existing simulation model and its reports
must be invariant when location metadata is absent, present, or round-tripped.

## Acceptance tests

1. V1, V2, V3, and V4 strict migrations preserve their existing model, routes,
   IDs, and V4 attachments while adding an empty V5 terminal-location list.
2. V5 requires both `route_attachments` and `terminal_locations`; empty and
   partial ordered lists round-trip with stable field names and exact finite
   f64 coordinates.
3. Reject missing/malformed lists or records, unknown fields, unknown
   component IDs, conductor-as-terminal targets, invalid component/terminal
   pairs, duplicate locations for one terminal, missing coordinates, and
   non-finite coordinates before project replacement.
4. Verify the typed `Point3` API retains SI coordinates exactly and rejects
   non-finite raw inputs. A finite coordinate outside viewport f32 range
   remains valid project data and produces an explicit viewport diagnostic.
5. A translation-invariance reference applies a common translation whose
   resulting f64 coordinates remain finite and preserve the represented input
   deltas, then confirms equal relative normalized positions. For the current
   `1e12 m` translation fixture, compare normalized display coordinates with
   an absolute `1e-5` tolerance; the fixture's source deltas are representable
   at that magnitude, and the bound covers final f32 conversion error. Verify
   route and marker coordinates use the same computed f64 origin and scale
   before f32 conversion. A one-point/coincident-anchor fixture uses the
   documented `1.0 m/display-unit` normalization fallback and maps its points
   to display origin without inserting physical extents.
6. Rendering tests show only explicitly stored terminal markers, place each
   at its corresponding transformed point, keep the symbol screen-sized, and
   include its point in Fit bounds. For one/coincident anchors, Fit uses the
   camera-only `1.0` display-unit radius, produces finite nonzero camera
   distance, suppresses a metric ruler, and leaves normalized scene bounds at
   the authored point only.
7. Inspector and accessibility output expose full-precision, unprojected SI
   coordinates and identify each marker as a location symbol. Geometry-free
   V5 projects with anchors hide the V1 illustrative meshes and their picking,
   show the anchor-only badge and accessible description, and exclude the
   hidden layer from Fit. Geometry-free V5 projects without anchors retain the
   existing V1 illustration. Routed projects show only routes plus explicit
   anchors in the shared world frame.
8. Compare deterministic solver reports and energy ledgers for identical
   models with no locations, explicit locations, and V5 round-tripped
   locations; all values remain unchanged. Confirm V4 route attachments remain
   unchanged and are not spatially checked against anchors.
9. Workbench Open, replacement validation, dirty-state comparison, route
   editing, and Save preserve the explicit locations and attachment data;
   V1–V4 inputs do not acquire markers.

The read-only slice does not include terminal-location editing, component
poses, component solids, electrical connectivity, or physics changes.
