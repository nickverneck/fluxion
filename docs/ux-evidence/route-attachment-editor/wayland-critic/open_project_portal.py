#!/usr/bin/env python3
"""Open the disposable saved project through the native GTK portal."""
import json
import subprocess
import sys
import time

import gi

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi

Atspi.init()
path = sys.argv[1]
clients = json.loads(subprocess.check_output(["hyprctl", "-j", "clients"], text=True))
portal = next(client for client in clients if client["class"] == "xdg-desktop-portal-gtk")
pid = portal["pid"]
window = "address:" + portal["address"]
desktop = Atspi.get_desktop(0)
app = next(
    desktop.get_child_at_index(index)
    for index in range(desktop.get_child_count())
    if desktop.get_child_at_index(index)
    and desktop.get_child_at_index(index).get_process_id() == pid
)


def walk(node):
    yield node
    for index in range(node.get_child_count()):
        child = node.get_child_at_index(index)
        if child:
            yield from walk(child)


chooser = next(node for node in walk(app) if node.get_name() == "File Chooser Widget")
assert chooser.get_action_iface().do_action(0), "could not enter the GTK location field"
time.sleep(0.2)


def key(name, mods=""):
    code = (
        "hl.dispatch(hl.dsp.send_shortcut({window="
        + json.dumps(window)
        + ",key="
        + json.dumps(name)
        + ",mods="
        + json.dumps(mods)
        + "}))"
    )
    result = subprocess.run(["hyprctl", "eval", code], text=True, capture_output=True)
    if result.returncode or result.stdout.strip() != "ok":
        raise RuntimeError((result.stdout + result.stderr).strip())
    time.sleep(0.055)


for character in path:
    key({"/": "slash", ".": "period", "-": "minus"}.get(character, character))
key("Return")
time.sleep(0.4)

button = next(
    node
    for node in walk(app)
    if node.get_name() == "Open project" and node.get_role_name() == "button"
)
state = button.get_state_set()
assert state.contains(Atspi.StateType.ENABLED), "Open project stayed disabled after the path was entered"
assert button.get_action_iface().do_action(0), "GTK Open project action failed"
print(json.dumps({"path": path, "portal_window": portal, "open_action": True}))
