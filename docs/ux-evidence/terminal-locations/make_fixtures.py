#!/usr/bin/env python3
"""Create disposable V1 and V5 fixtures for the terminal-location Wayland review."""
import json
from pathlib import Path

OUT = Path('/tmp/electrocad-terminal-locations-critic')
OUT.mkdir(parents=True, exist_ok=True)
IDS = {
    'battery': 'electrocad:fixed:battery:v1',
    'outbound': 'electrocad:fixed:outbound-conductor:v1',
    'return_conductor': 'electrocad:fixed:return-conductor:v1',
    'load': 'electrocad:fixed:resistive-load:v1',
}

def point(x, y, z):
    return {'x_m': x, 'y_m': y, 'z_m': z}

def v3_model(routed):
    def conductor(key, coords):
        row = {
            'instance_id': IDS[key],
            'material_profile_id': 'copper_iacs_standard_annealed_v1',
            'awg': 12,
            'initial_temperature_c': 25.0,
        }
        if routed:
            row['route'] = {'points': [point(*p) for p in coords]}
        else:
            row['length_m'] = 2.0
        return row
    return {
        'kind': 'lumped_resistive_discharge',
        'revision': 1,
        'battery': {
            'instance_id': IDS['battery'],
            'nominal_voltage_v': 48.0,
            'capacity_ah': 20.0,
            'internal_resistance_ohm': 0.08,
            'cutoff_voltage_v': 40.0,
            'cutoff_soc': 0.05,
            'initial_soc': 1.0,
        },
        'conductors': {
            'outbound': conductor('outbound', [(0.0, 0.0, 0.0), (1.0, 0.0, 0.0), (2.0, 0.0, 0.0)]),
            'return_conductor': conductor('return_conductor', [(0.0, 0.0, -0.25), (2.0, 0.0, -0.25)]),
        },
        'resistive_load': {'instance_id': IDS['load'], 'resistance_ohm': 24.0},
        'ambient_temperature_c': 25.0,
        'convection_coefficient_w_m2_k': 10.0,
    }

def location(component, terminal_id, xyz):
    return {
        'terminal': {'component_id': component, 'terminal_id': terminal_id},
        'position_m': point(*xyz),
    }

v1 = {
    'format': 'electrocad-project', 'schema_version': 1,
    'project': {
        'name': 'V1 legacy no-location fixture',
        'model': {
            'kind': 'lumped_resistive_discharge', 'revision': 1,
            'battery': {
                'nominal_voltage_v': 48.0, 'capacity_ah': 20.0,
                'internal_resistance_ohm': 0.08, 'cutoff_voltage_v': 40.0,
                'cutoff_soc': 0.05, 'initial_soc': 1.0,
            },
            'conductors': {
                'outbound': {
                    'material_profile_id': 'copper_iacs_standard_annealed_v1', 'awg': 12,
                    'length_m': 2.0, 'initial_temperature_c': 25.0,
                },
                'return_conductor': {
                    'material_profile_id': 'copper_iacs_standard_annealed_v1', 'awg': 12,
                    'length_m': 2.0, 'initial_temperature_c': 25.0,
                },
            },
            'load_resistance_ohm': 24.0,
            'ambient_temperature_c': 25.0,
            'convection_coefficient_w_m2_k': 10.0,
        },
    },
}
anchor_only = {
    'format': 'electrocad-project', 'schema_version': 5,
    'project': {
        'name': 'V5 anchor-only UX fixture',
        'model': v3_model(False),
        'route_attachments': [],
        'terminal_locations': [
            location(IDS['battery'], 'battery_positive', (-1.25, -0.6, 0.15)),
            location(IDS['battery'], 'battery_negative', (-1.25, 0.6, -0.1)),
            location(IDS['load'], 'load_a', (1.4, 0.0, 0.35)),
        ],
    },
}
routed = {
    'format': 'electrocad-project', 'schema_version': 5,
    'project': {
        'name': 'V5 routed UX fixture',
        'model': v3_model(True),
        'route_attachments': [{
            'conductor_id': IDS['outbound'], 'endpoint': 'start',
            'terminal': {'component_id': IDS['battery'], 'terminal_id': 'battery_positive'},
        }],
        'terminal_locations': [
            # Deliberately separate from the route endpoint: V5 does not infer contact.
            location(IDS['battery'], 'battery_positive', (-0.6, 1.2, 0.4)),
            location(IDS['load'], 'load_a', (2.7, 0.85, 0.55)),
        ],
    },
}
for name, value in [('v1-no-locations.json', v1), ('v5-anchor-only.json', anchor_only), ('v5-routed.json', routed)]:
    path = OUT / name
    path.write_text(json.dumps(value, indent=2, ensure_ascii=False) + '\n', encoding='utf-8')
    print(path)
