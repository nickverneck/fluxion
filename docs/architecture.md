# Architecture proposal

## Goals

ElectroCAD is a desktop engineering environment over an independent simulation engine. The project model owns physical design facts; transient solver state is separate and evolves over simulation time. UI, project persistence, rendering, and physics communicate through typed, versionable data rather than sharing implementation details.

The workspace currently contains `electrocad-units`, `electrocad-simulation`,
`electrocad-circuit`, `electrocad-electromagnetics`, and
`electrocad-project`. Additional crates should appear when a real dependency
boundary exists, not to match a future directory diagram.

## Initial crate boundaries

| Crate | Responsibility now | Later boundary |
|---|---|---|
| `electrocad-units` | SI `f64` quantities and safe constructors/conversions used by the MVP | reusable physical quantity contract |
| `electrocad-simulation` | validation, lumped circuit/thermal stepping, events, energy report, headless run | domain solver orchestration and adapters |
| `electrocad-project` | strict V1–V4 JSON DTOs, version/model/profile/instance identity checks, typed conversion, route and symbolic endpoint-attachment persistence, and full model validation | future migrations and project-library integration |
| UI prototype | feasibility only; not part of the workspace core | UI crate after renderer decision |

Avoid `core`, `materials`, `history`, `renderer`, and `optimization` crates until each has owned code and tests.

Project persistence uses a versioned DTO rather than serializing Rust solver
structs. It depends on the geometry and simulation models and Serde/serde_json,
while the simulation and units crates stay Serde-free. V1 stores length-only
design inputs; V2 stores both SI conductor routes and derives solver lengths
from them; V3 adds stable project-local IDs; V4 adds explicit symbolic route
endpoint-to-terminal references. Every version reconstructs a validated
`SimulationModel` and omits runtime state. V1–V3 migrate with no inferred
attachments. The workbench prototype provides typed-path Save/Open and keeps
V4 metadata through project reconstruction and route edits. See [the project
format](project-format.md).

The fixed discharge model exposes `DischargeRoleId` from the simulation crate
for its battery, outbound conductor, return conductor, and resistive load. Its
stable semantic keys are shared by workbench hierarchy/inspector selection and
viewport selection. V1 keeps the fixed illustrative scene. V2–V4 routed
projects display only the two persisted conductor route centerlines; symbolic
V4 attachments remain persistence metadata and do not supply poses or contact.
The renderer does not invent battery/load poses or terminal attachments and
does not render diameter-scaled conductor solids. The selected-wire
inspector derives the nominal bare-conductor diameter from AWG and states that insulation is
excluded. Both routes are
normalized together in an f64 local frame before conversion to render f32, and
the saved SI points are not changed. Collapsed f32 segments and unrepresentable
route bounds are reported as viewport errors. Picking in V2/V3 uses the rendered
line segments and can select only outbound or return; hierarchy and inspector
remain authoritative for battery/load. The view is not a physical scale or
field solution. V3 persists project-local instance IDs for the four fixed
named roles, while V1/V2 readers migrate by named role. Arbitrary component
collections, add/duplicate operations, and editing IDs or attachments in the
UI remain future work; array position is not identity. Attachments do not
change solver or report-ledger behavior.

## Core model direction

The initial API proposal is:

- `SimulationModel` (or `Design`): validated, immutable design/configuration inputs.
- `SimulationState`: mutable, serializable evolving state, including simulation time, battery state, conductor temperatures, and accumulated ledger values.
- `step(&model, &mut state, dt) -> Result<StepReport, SimError>`: deterministic headless advance, independent of real time.
- `run_until(...)`: repeated stepping to a requested time or explicit stop event, including a battery cutoff.
- `StepReport`: actual advanced duration, electrical observables, thermal state, energy terms, residual, and event/diagnostic data.

This is an initial proposal, not a frozen public API. It can evolve based on implementation and validation. Keep design inputs distinct from state even if the first Rust structs live in one crate. Avoid a generic trait object `Component` hierarchy until at least two real solver backends need it.

The first supported network is intentionally concrete: configurable battery equivalent circuit, two conductor instances closing one loop, and a resistive load. Electrical quantities are solved algebraically each step; thermal state changes over time and updates conductor resistance. Explicitly label this as a reduced-order model.

## Design and state ownership

- Design owns IDs, component parameters, material selections, geometry parameters, initial conditions, and model validity metadata.
- State owns voltage/current/temperature/SOC values that evolve, simulation time, event status, and integrated energy totals.
- A UI selection, camera, graph zoom, or active panel is view state, not physical design or simulation state.
- The fixed model's hierarchy and viewport refer to the same `DischargeRoleId`; this is role-level selection only. V2–V4 route rendering consumes the authoritative `ProjectGeometry` directly and keeps f64 project coordinates separate from normalized f32 display coordinates. V3 persists IDs for the four fixed named roles; V4 symbolic route attachments are separate explicit metadata and do not imply terminal placement or contact. Arbitrary component collections, add/duplicate operations, and component-backed 3D scenes still need a single authoritative design identity; array position is not identity. Geometry is not a second copy of circuit identity.
- A material definition should carry property value/model, units, reference temperature/frequency, valid range, source, and uncertainty when available.

## Coupling contract

Each physical coupling must state: quantity and units, sign convention, source of truth for state, update/synchronization rule, energy transfer ownership, and error/tolerance behavior. The MVP has a single circuit-to-thermal feedback path: current determines Joule heat; temperature determines resistance. The energy ledger must assign each transfer once.

Later domains may be orchestrated sequentially first, with iterative coupling where error/stability tests show it is required. Circuit, field, thermal, battery, and mechanical solvers must not each count the same boundary transfer as an external input or loss.

## Data flow and threading

The solver should accept an owned or immutable model snapshot and own its mutable state. UI work should send commands/events and receive immutable versioned reports/snapshots through a bounded channel. The UI must not block while a run executes. Cancellation and outdated-result suppression belong at the job boundary. The engine must not depend on UI channels or rendering crates.

## Numerical convention

All internal energy is in joules. Physical quantities are `f64` SI. Display conversions happen at IO/presentation boundaries. Every solver reports model assumptions and termination cause. A numerical residual is data, not a logging-only warning.

See [numerical methods](numerical-methods.md), [dependency evaluation](dependencies.md), and [technical risks](decisions/technical-risks.md).
Renderer evidence and the current non-commitment are in [the viewport feasibility decision](decisions/ui-3d-feasibility.md).
