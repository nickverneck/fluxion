# Explicit route endpoint to terminal metadata

**Status:** Implemented and independently reviewed  
**Scope:** Project persistence and validation only

## Context

V2/V3 projects persist conductor polylines and V3 adds project-local instance
IDs for the fixed battery, outbound conductor, return conductor, and load
roles. They do not define component terminal poses or electrical connectivity.
Route endpoint order and coordinate coincidence are therefore insufficient
evidence that a wire is connected to a battery or load.

Future physical scene rendering and route-current orientation need explicit
design metadata. This first slice must preserve that distinction without
changing the reduced-order solver or claiming spatial contact.

## Proposal

Add the ordered `route_attachments` list as a required property of the V4
`project` object. Its contents are optional, so the list may be empty or
partial for any project, including a routed project. Do not infer entries while
loading V1, V2, or V3.

Use typed application data equivalent to:

```rust
enum RouteEndpoint {
    Start,
    End,
}

enum ComponentTerminalId {
    BatteryPositive,
    BatteryNegative,
    LoadA,
    LoadB,
}

struct TerminalRef {
    component_id: ComponentInstanceId,
    terminal_id: ComponentTerminalId,
}

struct RouteAttachment {
    conductor_id: ComponentInstanceId,
    endpoint: RouteEndpoint,
    terminal: TerminalRef,
}
```

In V4 JSON, store the ordered list at `project.route_attachments`. Use these
stable field names and explicit string values:

```json
{
  "conductor_id": "electrocad:fixed:outbound-conductor:v1",
  "endpoint": "start",
  "terminal": {
    "component_id": "electrocad:fixed:battery:v1",
    "terminal_id": "battery_positive"
  }
}
```

V4 round trips preserve list order for deterministic serialization and user
authorship. List order has no connectivity, node-order, or current-direction
semantics.

`Start` and `End` refer only to the first and last vertices in the saved
conductor route. They do not declare conventional current direction. Terminal
IDs are stable schema names; the component instance ID identifies the target
among the current project's fixed named roles. V4 JSON should use explicit
stable string spellings for both endpoint and terminal IDs rather than relying
on Rust variant names.

For example, an explicit battery-positive attachment would identify the
outbound conductor instance ID, route endpoint `start`, battery instance ID,
and terminal ID `battery_positive`. This example is not a default topology.
Every attachment must be authored explicitly.

## Validation

The V4 project validator should reject:

- A conductor ID that does not resolve to the project's outbound or return
  conductor instance.
- An attachment whose conductor has no saved route.
- A target component ID that is unknown or names a conductor rather than the
  battery or resistive load.
- A terminal ID that is not valid for the referenced component (battery
  positive/negative or load A/B).
- More than one attachment for the same `(conductor_id, endpoint)` or the
  same `(component_id, terminal_id)`.
- Duplicate or otherwise malformed attachment records.

Partial attachment lists are valid while editing. A routed project with no
attachments remains valid. Do not compare endpoint and terminal coordinates:
no terminal poses exist yet, and coordinate overlap must not fabricate a
contact. Existing `ComponentInstanceId` validation and project-wide identity
uniqueness remain authoritative.

## Migration and compatibility

- Increment the serialized project schema to V4 and add a strict V4 DTO.
- Keep V1, V2, and V3 DTOs strict and unchanged. Their migrations preserve
  existing lengths, routes, names, and deterministic/project-local component
  IDs while setting attachments to an empty list.
- V4 requires and always emits the attachment-list property, including an empty
  list.
- Existing constructors continue to create projects without attachments. Add
  one explicit constructor or validated builder method for supplying them;
  validate all candidates before replacing a project.
- `Project::into_all_parts` must return attachments along with name, model,
  optional geometry, and component IDs. Update all callers for the API change.
  `into_parts` and `into_model` may remain intentionally lossy compatibility
  conveniences only if their documentation explicitly states that they drop
  attachments as well as the other optional design data they already omit.
- The workbench can load V1–V4 and should save V4 through the same authoritative
  project model. No UI for editing attachments is part of this slice.

## Explicit limits

Attachments are symbolic design references only. They do not add terminal
positions or orientations, contact tolerances, a general electrical netlist,
connectivity validation beyond valid references/uniqueness, circuit-solver
behavior, route-current sign/direction, electromagnetic source orientation,
energy transfer, or component geometry. Simulation and renderer behavior must
remain unchanged when attachments are present or absent.

## Acceptance tests

1. V1 length-only migration writes V4 with deterministic IDs and no routes or
   attachments.
2. V2 migration preserves both SI routes and adds no attachments.
3. Geometry-free and routed V3 migrations preserve lengths/routes and component
   IDs while adding no attachments.
4. V4 round-trip preserves ordered attachment records and stable IDs.
5. Valid start/end references to each current battery/load terminal pass.
6. Unknown components, invalid role/terminal combinations, duplicate route
   endpoints, duplicate terminals, and attachment to a conductor without a
   route fail before project replacement.
7. Routed projects with coincident endpoints remain unattached when metadata
   is absent; explicit metadata is preserved without any coordinate-based
   inference.
8. Constructors, accessors, equality/dirty-state comparisons, and
   `into_all_parts` preserve all attachment data; legacy lossy accessors are
   explicitly documented and tested.
9. Run the workspace and prototype project Save/Open regressions to confirm
   V1–V3 compatibility and V4 typed-path persistence. Project files do not
   store results or ledgers; instead, compare deterministic solver reports and
   ledgers from the same model configuration with no attachments and with
   round-tripped passive attachments, and verify they are unchanged.
