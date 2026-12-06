# V4 symbolic route-to-terminal attachments

## Scope

Project schema V4 stores explicit references from saved conductor route endpoints to the named terminals of the fixed battery and resistive-load roles. `project.route_attachments` is required in V4 JSON; its ordered list may be empty or partial. V1, V2, and V3 files remain strict and migrate to an empty attachment list. No route order or coordinate coincidence is used to infer an attachment.

The metadata is symbolic only. It does not add terminal positions/orientations, spatial contact checks, a netlist solver, route-current direction, electromagnetic source orientation, energy transfers, or component geometry. The headless simulation model and solver behavior are unchanged.

## Data and validation

The project API provides `RouteEndpoint::{Start, End}`, stable `ComponentTerminalId` names, `TerminalRef`, and `RouteAttachment`. The V4 DTO writes explicit endpoint strings (`start`, `end`) and terminal strings (`battery_positive`, `battery_negative`, `load_a`, `load_b`) in a deterministic ordered list.

Validation requires a known outbound/return conductor ID with saved route geometry, a battery or resistive-load component ID, and a terminal valid for that component role. Each conductor endpoint and each named component terminal may appear at most once. Partial attachment lists are valid. Constructors create projects with no attachments; `with_route_attachments` validates a complete candidate list before replacing it. `with_component_ids` remaps existing references by fixed semantic role. `into_all_parts` returns the attachments, while the older `into_parts` and `into_model` explicitly document their intentional data loss.

The project crate tests cover V1/V2/V3 migration (length-only and routed), deterministic V4 serialization and ordered round-trip, unknown/invalid/duplicate references, strict unknown and missing fields, no-route rejection, coincident route points without inferred attachments, component-ID remapping, and identical simulation reports/ledger with metadata present or absent.

## Workbench preservation

The Workbench retains attachments as read-only project state. It includes them in project dirty-state comparison and passes them through candidate construction, Open, route-point edits, route-topology edits, and Save. Invalid attachment metadata rejects the candidate before it can replace the active design. No attachment editor was added.

A GPUI TestPlatform regression opens a V4 project with an explicit attachment, edits an interior saved route point, saves through the Workbench path, reopens the file, and verifies that both the geometry edit and exact attachment survive.

## Validation

- `cargo test --workspace --quiet`: **198 passed** (including 29 project tests and CLI unit/integration coverage).
- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support`: **366 passed**.
- Strict workspace Clippy and strict prototype Clippy with all targets/features: passed.
- Workspace/prototype check and build: passed.
- Workspace/prototype format checks and `git diff --check`: passed.
- Fresh independent project-schema and Workbench-integration source reviews: no blockers; see the [source review](source-review.md).

This is persistence and validation coverage only. It does not validate spatial terminal contact or electrical connectivity physics.
