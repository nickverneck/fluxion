# ElectroCAD project format

## Supported schema versions

`electrocad-project` owns a versioned JSON DTO for the current lumped
battery/two-conductor/resistive-load design. The DTO is intentionally separate
from `SimulationConfig`; `electrocad-simulation` and `electrocad-units` remain
Serde-free and usable without desktop or renderer dependencies. Every supported
version records design inputs only. They do not store simulation state, run
history, checkpoints, reports, or cached results. Readers accept V1 through V7.
The writer emits V6 for flat OCV and V7 for affine OCV in both geometry-free
and routed projects.

The document has two version identifiers with different meanings:

- `schema_version` describes the JSON document structure.
- `model.kind` and `model.revision` identify the physics model and its
  assumptions. V1 through V5 accept `lumped_resistive_discharge`, revision `1`;
  V6 writes revision `2` for the optional battery polarization branch.
  V7 writes revision `3` for affine battery OCV.

Unknown fields are rejected in each version. A reader rejects other schema
versions, model kinds/revisions, and material profile IDs instead of guessing
how to interpret them. Every unit-bearing model value is converted to a typed SI
quantity; state of charge remains dimensionless and AWG remains a discrete
gauge value. The complete configuration is passed through
`SimulationModel::new` before a `Project` is returned. JSON object field order
is fixed by the DTO, making `Project::to_json_pretty` deterministic for a given
project. Saving a V1 through V5 project upgrades its document to V6 while
preserving its length-only or routed geometry representation, disabling
polarization, and adding no inferred route attachments or terminal locations.

## Fields

```json
{
  "format": "electrocad-project",
  "schema_version": 1,
  "project": {
    "name": "48 V discharge",
    "model": {
      "kind": "lumped_resistive_discharge",
      "revision": 1,
      "battery": {
        "nominal_voltage_v": 48.0,
        "capacity_ah": 20.0,
        "internal_resistance_ohm": 0.08,
        "cutoff_voltage_v": 40.0,
        "cutoff_soc": 0.05,
        "initial_soc": 1.0
      },
      "conductors": {
        "outbound": {
          "material_profile_id": "copper_iacs_standard_annealed_v1",
          "awg": 12,
          "length_m": 2.0,
          "initial_temperature_c": 25.0
        },
        "return_conductor": {
          "material_profile_id": "copper_iacs_standard_annealed_v1",
          "awg": 12,
          "length_m": 2.0,
          "initial_temperature_c": 25.0
        }
      },
      "load_resistance_ohm": 24.0,
      "ambient_temperature_c": 25.0,
      "convection_coefficient_w_m2_k": 10.0
    }
  }
}
```

Voltage, resistance, capacity, length, temperature, and convection coefficient
field names declare their units. SOC values are dimensionless fractions in
`[0, 1]`; the model requires cutoff SOC to be below initial SOC. Conductor AWG
is supported from 0 through 40. Further cross-field and material operating
range checks are those enforced by the current headless model.

## V2 physical conductor routes

V2 adds a physical route for each fixed conductor role. Points are ordered SI
coordinates (`x_m`, `y_m`, `z_m`) joined by straight segments. The solver length
for each conductor is the measured sum of those segments. V2 has no
`length_m` field on conductors, preventing duplicate or conflicting length
inputs. `Project::new_with_geometry` applies route lengths before validating
the final `SimulationModel`.

```json
{
  "format": "electrocad-project",
  "schema_version": 2,
  "project": {
    "name": "Routed discharge",
    "model": {
      "kind": "lumped_resistive_discharge",
      "revision": 1,
      "battery": {
        "nominal_voltage_v": 48.0,
        "capacity_ah": 20.0,
        "internal_resistance_ohm": 0.08,
        "cutoff_voltage_v": 40.0,
        "cutoff_soc": 0.05,
        "initial_soc": 1.0
      },
      "conductors": {
        "outbound": {
          "material_profile_id": "copper_iacs_standard_annealed_v1",
          "awg": 12,
          "route": {
            "points": [
              { "x_m": 0.0, "y_m": 0.0, "z_m": 0.0 },
              { "x_m": 0.0, "y_m": 0.0, "z_m": 1.0 }
            ]
          },
          "initial_temperature_c": 25.0
        },
        "return_conductor": {
          "material_profile_id": "copper_iacs_standard_annealed_v1",
          "awg": 12,
          "route": {
            "points": [
              { "x_m": 0.0, "y_m": 0.0, "z_m": 0.0 },
              { "x_m": 1.0, "y_m": 0.0, "z_m": 0.0 }
            ]
          },
          "initial_temperature_c": 25.0
        }
      },
      "load_resistance_ohm": 24.0,
      "ambient_temperature_c": 25.0,
      "convection_coefficient_w_m2_k": 10.0
    }
  }
}
```

Each route must have at least two points and every segment must have positive,
representable length. Non-finite coordinates, adjacent duplicate points,
distance overflow, and accumulated-length overflow are rejected. The model
constructor validates the resulting configuration. V1 remains a strict
length-only schema; loading it never fabricates or infers route coordinates.
The solver still consumes only total conductor length, so `model.kind` and
`model.revision` remain unchanged at revision 1.

## V3 persistent component instance IDs

V3 adds a project-local `instance_id` to the battery, each named conductor,
and resistive load. IDs are case-sensitive ASCII tokens of 1–128 bytes using
letters, digits, `-`, `_`, `.`, or `:`. They must be unique within one project;
they are not globally unique identifiers. The named V3 fields determine each
component's current role. The IDs are stable identities for future add/duplicate
support and are never inferred from array positions.

V3 retains the V1/V2 physical representation rules: a conductor contains
exactly one of `length_m` or `route`. New geometry-free projects and migrated
V1 files use `length_m`; routed projects and migrated V2 files retain their SI
route points. The other V3 fields keep the same units and validation rules as
the earlier versions. A routed V3 project has this structure:

```json
{
  "format": "electrocad-project",
  "schema_version": 3,
  "project": {
    "name": "Routed discharge",
    "model": {
      "kind": "lumped_resistive_discharge",
      "revision": 1,
      "battery": {
        "instance_id": "electrocad:fixed:battery:v1",
        "nominal_voltage_v": 48.0,
        "capacity_ah": 20.0,
        "internal_resistance_ohm": 0.08,
        "cutoff_voltage_v": 40.0,
        "cutoff_soc": 0.05,
        "initial_soc": 1.0
      },
      "conductors": {
        "outbound": {
          "instance_id": "electrocad:fixed:outbound-conductor:v1",
          "material_profile_id": "copper_iacs_standard_annealed_v1",
          "awg": 12,
          "route": {
            "points": [
              { "x_m": 0.0, "y_m": 0.0, "z_m": 0.0 },
              { "x_m": 0.0, "y_m": 0.0, "z_m": 1.0 }
            ]
          },
          "initial_temperature_c": 25.0
        },
        "return_conductor": {
          "instance_id": "electrocad:fixed:return-conductor:v1",
          "material_profile_id": "copper_iacs_standard_annealed_v1",
          "awg": 12,
          "route": {
            "points": [
              { "x_m": 0.0, "y_m": 0.0, "z_m": 0.0 },
              { "x_m": 1.0, "y_m": 0.0, "z_m": 0.0 }
            ]
          },
          "initial_temperature_c": 25.0
        }
      },
      "resistive_load": {
        "instance_id": "electrocad:fixed:resistive-load:v1",
        "resistance_ohm": 24.0
      },
      "ambient_temperature_c": 25.0,
      "convection_coefficient_w_m2_k": 10.0
    }
  }
}
```

V1 and V2 readers assign deterministic IDs to their existing named roles when
loading. That migration preserves routed V2 geometry and does not invent route
coordinates for length-only V1 files. Saving the migrated project writes those
IDs in V5.

## V4 symbolic route attachments

V4 adds the ordered `project.route_attachments` list. It associates an explicit
saved conductor route endpoint with one named terminal on the project's fixed
battery or resistive load. The list can be empty or partial; an empty list is
valid even when routes have coincident coordinates. Endpoint order and point
coordinates do not imply connectivity or current direction.

```json
"route_attachments": [
  {
    "conductor_id": "electrocad:fixed:outbound-conductor:v1",
    "endpoint": "start",
    "terminal": {
      "component_id": "electrocad:fixed:battery:v1",
      "terminal_id": "battery_positive"
    }
  }
]
```

The stable endpoint strings are `start` and `end`. Stable terminal strings are
`battery_positive`, `battery_negative`, `load_a`, and `load_b`; battery
terminals can refer only to the battery role and load terminals only to the
resistive-load role. Conductor IDs must identify the outbound or return role,
and the conductor must have a saved route. A route endpoint and a component
terminal can each appear in at most one attachment. Unknown IDs, invalid
role/terminal pairs, duplicates, and references without routed geometry are
rejected. V4 rejects unknown fields at every DTO level.

V1, V2, and V3 DTOs remain strict and unchanged. Their migrations assign or
preserve project-local component IDs according to their version and always set
`route_attachments` to an empty list; no connectivity is inferred. V4
serialization emits the list even when empty and preserves attachment order
for deterministic serialization. V5 preserves this list independently from
terminal locations. These references do not define terminal poses, contact, a
netlist, or physics behavior.

## V5 explicit terminal locations

V5 adds the required ordered `project.terminal_locations` list. Each entry
names one battery or resistive-load terminal through the existing `TerminalRef`
stable IDs and gives that terminal an explicitly authored point in the shared
project/world Cartesian frame, in SI meters:

```json
"terminal_locations": [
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
]
```

The valid fixed-model pairs are battery `battery_positive` and
`battery_negative`, and resistive-load `load_a` and `load_b`. Each terminal can
have at most one location. The list may be empty or partial. Coordinates must
be finite `f64` values; finite coordinates that exceed a renderer's numeric
range remain valid project data and are reported by that renderer. Positions
are not local offsets, component poses, terminal surfaces, or connectivity.
They add no contact tolerance, current direction, netlist, or simulation
behavior. No coordinates are inferred during migration.

V1 through V4 DTOs remain strict. Their migrations preserve their existing
lengths, routes, IDs, and V4 attachments, while initializing terminal
locations to an empty list. V5 always requires and writes both lists,
`route_attachments` and `terminal_locations`, even when either is empty.
Unknown fields, malformed references, duplicate terminal locations, invalid
terminal-role pairs, and non-finite coordinates are rejected. V5 validation
does not compare location points with route endpoints or infer contact from
coordinate coincidence.

## V6 optional battery polarization branch

V6 retains the V5 route, component-ID, attachment, and terminal-location
fields, and adds the required `battery.polarization_branch` field. It is `null`
when disabled, or contains one series Thevenin `Rp || Cp` model when enabled:

```json
"battery": {
  "instance_id": "electrocad:fixed:battery:v1",
  "nominal_voltage_v": 48.0,
  "capacity_ah": 20.0,
  "internal_resistance_ohm": 0.08,
  "cutoff_voltage_v": 40.0,
  "cutoff_soc": 0.05,
  "initial_soc": 1.0,
  "polarization_branch": {
    "resistance_ohm": 0.075,
    "capacitance_f": 8000.0
  }
}
```

Both parameters must be finite and positive. A `null` branch preserves the
revision-1 flat-OCV circuit model and its existing calculation path. With a
branch enabled, V6 requires model revision `2`; the branch is one discharge-only
element with constant nominal OCV. It does not add electrochemistry, charging,
or SOC-dependent OCV. Parameter values are authored design inputs, not a claim
that they match a specific cell.

V6 is strict, including the branch object. The branch field is required even
when null, and unknown branch fields are rejected. V1–V5 keep their original
strict DTOs and revision-1 identity. Loading any of them initializes
`polarization_branch` to disabled; saving writes V6 with a null branch. Existing
routes, IDs, attachments, and terminal locations are preserved by these
migrations without inferring geometry or electrical connectivity.

## Fixed-model role IDs and legacy compatibility

The simulation API defines stable semantic role keys `battery`,
`outbound_conductor`, `return_conductor`, and `resistive_load`. They identify
the four named roles in the current fixed model and are shared with the
workbench and illustrative renderer. V1's `battery`, `conductors.outbound`,
`conductors.return_conductor`, and `load_resistance_ohm` fields, V2's named
route roles, and V3's named roles map explicitly during conversion. V3
instance IDs add project identity to these roles without changing the current
solver's fixed two-conductor storage mapping.

## Stable material profile IDs

The built-in IDs identify immutable semantic data, not just a display label:

| ID | Material profile |
|---|---|
| `copper_iacs_standard_annealed_v1` | Copper IACS / standard annealed conductor |
| `aluminum_1350_ec_h1x_maximum_v1` | Aluminum 1350 EC H1x maximum |

The IDs are stored with the source-backed `MaterialProfile` definitions in the
simulation crate. Changing a profile's property data, source interpretation,
or applicable model meaning requires a new ID. Existing files keep referring to
the exact profile semantics they named. Provenance, valid temperature ranges,
and uncertainty caveats are documented in [material data research](material-data-research.md)
and exposed by the built-in profile.

## API and boundaries

The crate exposes `Project::new`, `Project::new_with_geometry`,
`Project::with_component_ids`, `Project::with_route_attachments`,
`Project::with_terminal_locations`,
`Project::from_json`, `Project::to_json_pretty`, access to optional geometry,
component IDs, attachments, and terminal locations, and `Project::into_all_parts`
for consuming a project without dropping its name, model, geometry, IDs,
attachments, or terminal locations. New
projects use deterministic named-role IDs by default; callers that already own
validated custom IDs can apply them with `with_component_ids`, which remaps any
existing attachments and terminal locations by fixed semantic role.
`with_route_attachments` and `with_terminal_locations` validate all candidate
references before returning an updated project.
`Project::into_parts` remains for compatibility and drops geometry, IDs, attachments, and terminal
locations; `Project::into_model` also drops optional geometry, IDs, attachments,
and terminal locations.
The crate itself does not provide filesystem APIs, a file chooser, or a
project library. The separate GPUI prototype uses this codec for typed-path
Save/Open; native file selection and the project library remain open under P1
#5. Keep a typed-path fallback while Linux Wayland/XDG portal behavior is
evaluated. This codec is a headless persistence boundary, not part of the UI
layer. The GPUI Workbench carries terminal locations through load, replacement
validation, dirty-state comparison, route edits, Save, and reopen. The initial
UI slice renders the authored anchors in the shared route/anchor SI transform
and exposes their exact coordinates; it does not edit their positions or infer
component bodies, contact, or electrical connectivity. Conductor length
remains read-only when a route is present because solver length is derived
from that route. Anchors alone do not imply physical conductor solids, contact,
or dimensional measurement.

## V7 battery voltage as a function of charge

The V7 battery adds a required finite `empty_voltage_v` strictly between zero
and `nominal_voltage_v`. These voltages specify unloaded values at SOC 0 and
1, with linear interpolation in between. Set `polarization_branch` to null.
The model rejects simultaneous affine OCV and RC polarization. V1–V6 inputs
continue to use flat OCV. See the [routed example](../experiments/discharge.json).
Experiment 2 adds run-specific thermal boundary inputs via the headless API
or `electrocad-sim`. The project file does not persist them.
