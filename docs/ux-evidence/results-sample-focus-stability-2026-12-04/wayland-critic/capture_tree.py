#!/usr/bin/env python3
"""Capture one process's live AT-SPI tree as JSON."""

import argparse
import json
import sys
import time

import gi

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi


def safe(call, default=None):
    try:
        return call()
    except Exception:
        return default


def node_data(node):
    rect = safe(lambda: node.get_extents(Atspi.CoordType.SCREEN))
    extents = None if rect is None else {
        "x": rect.x,
        "y": rect.y,
        "width": rect.width,
        "height": rect.height,
    }
    state_set = safe(node.get_state_set)
    states = []
    if state_set is not None:
        for state_name in (
            "ACTIVE", "BUSY", "ENABLED", "FOCUSABLE", "FOCUSED", "SELECTED",
            "SHOWING", "SENSITIVE", "VISIBLE", "EDITABLE", "READ_ONLY",
        ):
            state = getattr(Atspi.StateType, state_name)
            if safe(lambda: state_set.contains(state), False):
                states.append(state_name.lower())
    actions = []
    action_iface = safe(node.get_action_iface)
    if action_iface is not None:
        for index in range(safe(node.get_n_actions, 0)):
            actions.append(safe(lambda index=index: node.get_action_name(index), ""))
    value = None
    if "Value" in safe(node.get_interfaces, []):
        iface = safe(node.get_value_iface)
        if iface is not None:
            value = safe(iface.get_current_value)
    text = None
    if "Text" in safe(node.get_interfaces, []):
        text = safe(lambda: Atspi.Text.get_text(node, 0, -1))
    return {
        "role": safe(node.get_role_name, ""),
        "name": safe(node.get_name, "") or "",
        "description": safe(node.get_description, "") or "",
        "accessible_id": safe(node.get_accessible_id, "") or "",
        "extents_screen": extents,
        "states": states,
        "actions": actions,
        "value": value,
        "text": text,
        "interfaces": safe(node.get_interfaces, []),
        "children": [node_data(node.get_child_at_index(i)) for i in range(safe(node.get_child_count, 0))],
    }


parser = argparse.ArgumentParser()
parser.add_argument("pid", type=int)
parser.add_argument("output")
parser.add_argument("--settle", type=float, default=0.25)
args = parser.parse_args()

Atspi.init()
time.sleep(args.settle)
desktop = Atspi.get_desktop(0)
app = None
for index in range(desktop.get_child_count()):
    candidate = desktop.get_child_at_index(index)
    if safe(candidate.get_process_id, -1) == args.pid:
        app = candidate
        break
if app is None:
    print(f"AT-SPI process {args.pid} not found", file=sys.stderr)
    raise SystemExit(2)

snapshot = {
    "pid": args.pid,
    "captured_unix_time": time.time(),
    "tree": node_data(app),
}
with open(args.output, "w", encoding="utf-8") as stream:
    json.dump(snapshot, stream, ensure_ascii=False, indent=2)
    stream.write("\n")
