# ElectroCAD project format

## Supported schema versions

`electrocad-project` owns a versioned JSON DTO for the current lumped
battery/two-conductor/resistive-load design. The DTO is intentionally separate
from `SimulationConfig`; `electrocad-simulation` and `electrocad-units` remain
Serde-free and usable without desktop or renderer dependencies. Both versions
record design inputs only. They do not store simulation state, run history,
checkpoints, reports, or cached results.

The document has two version identifiers with different meanings:

- `schema_version` describes the JSON document structure.
- `model.kind` and `model.revision` identify the physics model and its
  assumptions. V1 and V2 accept `lumped_resistive_discharge`, revision `1`.

Unknown fields are rejected in each version. A reader rejects other schema
versions, model kinds/revisions, and material profile IDs instead of guessing
how to interpret them. Every unit-bearing model value is converted to a typed SI
quantity; state of charge remains dimensionless and AWG remains a discrete
gauge value. The complete configuration is passed through
`SimulationModel::new` before a `Project` is returned. JSON object field order
is fixed by the DTO, making `Project::to_json_pretty` deterministic for a given
project. Geometry-free projects continue to serialize as V1 so existing
length-only files retain their original schema.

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

## Fixed-model role IDs and V1 compatibility

The simulation API defines stable semantic role keys `battery`,
`outbound_conductor`, `return_conductor`, and `resistive_load`. They identify
the four named roles in the current fixed model and are shared with the
workbench and illustrative renderer. V1's `battery`, `conductors.outbound`,
`conductors.return_conductor`, and `load_resistance_ohm` fields and V2's named
route roles map to them during conversion.

These keys do not identify arbitrary component instances. If a later schema
supports adding or duplicating components, it must introduce persistent
instance IDs through an explicit schema-version migration. The fixed two-wire
array slots are only the current solver's storage mapping for outbound and
return roles; array position is not identity.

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
`Project::from_json`, `Project::to_json_pretty`, access to optional geometry,
and `Project::into_parts` for consuming a project without dropping geometry.
`Project::into_model` remains for compatibility and drops optional geometry.
The crate itself does not provide filesystem APIs, a file chooser, or a
project library. The
separate GPUI prototype uses this codec for typed-path Save/Open; native file
selection and the project library remain open under P1 #5. Keep a typed-path
fallback while Linux Wayland/XDG portal behavior is evaluated. This codec is a
headless persistence boundary, not part of the UI layer. The workbench loads
and saves V2 routes and includes route geometry in its dirty-state comparison.
Conductor length is read-only when a route is present because the solver length
is derived from that route. Route point editing and physical wgpu rendering
remain open; the viewport stays explicitly illustrative and does not imply
that it depicts the saved coordinates.
