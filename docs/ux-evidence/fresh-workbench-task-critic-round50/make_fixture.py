#!/usr/bin/env python3
import json
from pathlib import Path

fixture_path = Path('/tmp/electrocad-round50-route.json')
points = {
    'outbound': [(0.0, 0.0, 0.0), (0.0, 0.0, 2.0), (1.0, 0.0, 2.0)],
    'return_conductor': [(0.0, 0.05, 0.0), (0.0, 0.05, 2.0), (1.0, 0.05, 2.0)],
}
def route(role):
    return {'points': [{'x_m': x, 'y_m': y, 'z_m': z} for x, y, z in points[role]]}
fixture = {
    'format': 'electrocad-project',
    'schema_version': 3,
    'project': {
        'name': 'Round 50 routed task fixture',
        'model': {
            'kind': 'lumped_resistive_discharge',
            'revision': 1,
            'battery': {
                'instance_id': 'electrocad:fixed:battery:v1',
                'nominal_voltage_v': 48.0,
                'capacity_ah': 20.0,
                'internal_resistance_ohm': 0.08,
                'cutoff_voltage_v': 40.0,
                'cutoff_soc': 0.05,
                'initial_soc': 1.0,
            },
            'conductors': {
                'outbound': {
                    'instance_id': 'electrocad:fixed:outbound-conductor:v1',
                    'material_profile_id': 'copper_iacs_standard_annealed_v1',
                    'awg': 12,
                    'route': route('outbound'),
                    'initial_temperature_c': 25.0,
                },
                'return_conductor': {
                    'instance_id': 'electrocad:fixed:return-conductor:v1',
                    'material_profile_id': 'copper_iacs_standard_annealed_v1',
                    'awg': 12,
                    'route': route('return_conductor'),
                    'initial_temperature_c': 25.0,
                },
            },
            'resistive_load': {
                'instance_id': 'electrocad:fixed:resistive-load:v1',
                'resistance_ohm': 24.0,
            },
            'ambient_temperature_c': 25.0,
            'convection_coefficient_w_m2_k': 10.0,
        },
    },
}
fixture_path.write_text(json.dumps(fixture, indent=2, ensure_ascii=False) + '\n')
print(fixture_path)
