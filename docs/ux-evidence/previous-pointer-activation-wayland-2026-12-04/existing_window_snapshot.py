#!/usr/bin/python3
import json
import sys
import time
import gi

gi.require_version('Atspi', '2.0')
from gi.repository import Atspi

pid = int(sys.argv[1])
Atspi.init()
time.sleep(0.35)
desktop = Atspi.get_desktop(0)

def walk(node):
    yield node
    for index in range(node.get_child_count()):
        child = node.get_child_at_index(index)
        if child:
            yield from walk(child)

app = None
for index in range(desktop.get_child_count()):
    candidate = desktop.get_child_at_index(index)
    if candidate and candidate.get_name() == 'electrocad-workbench-prototype' and candidate.get_process_id() == pid:
        app = candidate
        break
if app is None:
    raise RuntimeError(f'AT-SPI app PID {pid} not found')
rows = []
for node in walk(app):
    name = node.get_name() or ''
    if name.startswith((
        'Project name', 'Battery:', 'Outbound wire:', 'Return wire:', 'Load:',
        'Current chart,', 'Terminal/load chart,', 'Wire temp chart,',
        'Sample ', 'Run #', 'Complete ·', 'Simulation ',
        'Battery capacity', 'Battery internal resistance', 'Battery nominal voltage',
        'Battery terminal voltage cutoff', 'Load resistance', 'Absolute simulation target time',
    )):
        row = {
            'name': name,
            'role': node.get_role_name(),
            'enabled': node.get_state_set().contains(Atspi.StateType.ENABLED),
            'focused': node.get_state_set().contains(Atspi.StateType.FOCUSED),
            'selected': node.get_state_set().contains(Atspi.StateType.SELECTED),
        }
        if node.get_role_name() == 'entry':
            try:
                row['value'] = Atspi.Text.get_text(node, 0, -1)
            except Exception:
                pass
        rows.append(row)
print(json.dumps({'pid': pid, 'rows': rows}, ensure_ascii=False))
