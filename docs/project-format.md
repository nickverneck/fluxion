# ElectroCAD project format

## V1 scope

`electrocad-project` owns a versioned JSON DTO for the current lumped
battery/two-conductor/resistive-load design. The DTO is intentionally separate
from `SimulationConfig`; `electrocad-simulation` and `electrocad-units` remain
Serde-free and usable without desktop or renderer dependencies. V1 records
design inputs only. It does not store simulation state, run history,
checkpoints, reports, or cached results.

The document has two version identifiers with different meanings:

- `schema_version` describes the JSON document structure.
- `model.kind` and `model.revision` identify the physics model and its
  assumptions. V1 accepts `lumped_resistive_discharge`, revision `1`.

Unknown fields are rejected in V1. A reader rejects other schema versions,
model kinds/revisions, and material profile IDs instead of guessing how to
interpret them. Every unit-bearing model value is converted to a typed SI
quantity; state of charge remains dimensionless and AWG remains a discrete
gauge value. The complete configuration is passed through
`SimulationModel::new` before a `Project` is returned. JSON object field order
is fixed by the DTO, making `Project::to_json_pretty` deterministic for a given
project.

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

## Fixed-model role IDs and V1 compatibility

The simulation API defines stable semantic role keys `battery`,
`outbound_conductor`, `return_conductor`, and `resistive_load`. They identify
the four named roles in the current fixed model and are shared with the
workbench and illustrative renderer; they are not serialized in V1. V1's
`battery`, `conductors.outbound`, `conductors.return_conductor`, and
`load_resistance_ohm` fields already map to those roles during conversion, so
the role-ID addition does not alter existing project JSON or round trips.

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

The crate exposes `Project::new`, `Project::from_json`,
`Project::to_json_pretty`, and access to the validated model. The crate itself
does not provide filesystem APIs, a file chooser, or a project library. The
separate GPUI prototype uses this codec for typed-path Save/Open; native file
selection and the project library remain open under P1 #5. Keep a typed-path
fallback while Linux Wayland/XDG portal behavior is evaluated. This codec is a
headless persistence boundary, not part of the UI layer.
