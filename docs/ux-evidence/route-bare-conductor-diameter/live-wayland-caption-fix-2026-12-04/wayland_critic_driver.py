#!/usr/bin/python3
"""Self-contained native Wayland reviewer driver for the AWG diameter UI."""

import json
import subprocess
import sys
import time
from pathlib import Path

import gi

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi


ROOT = Path(__file__).resolve().parent
PID = 28826
APP = "electrocad-workbench-prototype"
Atspi.init()


def hypr(code):
    output = subprocess.check_output(["hyprctl", "eval", code], text=True).strip()
    if output != "ok":
        raise RuntimeError(output)


def client():
    clients = json.loads(subprocess.check_output(["hyprctl", "clients", "-j"], text=True))
    return next(c for c in clients if c["pid"] == PID)


def walk(node):
    yield node
    for i in range(node.get_child_count()):
        child = node.get_child_at_index(i)
        if child:
            yield from walk(child)


def app_node():
    desktop = Atspi.get_desktop(0)
    for i in range(desktop.get_child_count()):
        node = desktop.get_child_at_index(i)
        if node and node.get_name() == APP and node.get_process_id() == PID:
            return node
    raise RuntimeError(f"AT-SPI application node missing for PID {PID}")


def nodes():
    return list(walk(app_node()))


def name(node):
    return node.get_name() or ""


def state(node):
    states = node.get_state_set()
    return {
        key: states.contains(getattr(Atspi.StateType, val))
        for key, val in (
            ("enabled", "ENABLED"),
            ("sensitive", "SENSITIVE"),
            ("focused", "FOCUSED"),
            ("focusable", "FOCUSABLE"),
            ("selected", "SELECTED"),
            ("showing", "SHOWING"),
            ("visible", "VISIBLE"),
        )
    }


def row(node):
    result = {"name": name(node), "role": node.get_role_name(), **state(node)}
    try:
        description = node.get_description()
        if description:
            result["description"] = description
    except Exception:
        pass
    try:
        bounds = Atspi.Component.get_extents(node, Atspi.CoordType.SCREEN)
        result["bounds"] = [bounds.x, bounds.y, bounds.width, bounds.height]
    except Exception:
        pass
    try:
        if node.get_role_name() == "entry":
            result["value"] = Atspi.Text.get_text(node, 0, -1)
    except Exception:
        pass
    return result


def exact(target):
    for node in nodes():
        if name(node) == target:
            return node
    raise RuntimeError(f"AT-SPI name missing: {target!r}")


def prefix(target):
    for node in nodes():
        if name(node).startswith(target):
            return node
    raise RuntimeError(f"AT-SPI prefix missing: {target!r}")


def snapshot(label):
    current = client()
    tree = [row(node) for node in nodes() if name(node)]
    payload = {
        "label": label,
        "pid": PID,
        "window": {
            key: current[key]
            for key in ("pid", "address", "workspace", "at", "size", "floating", "xwayland")
        },
        "rows": tree,
    }
    path = ROOT / f"{label}.json"
    path.write_text(json.dumps(payload, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({"event": "snapshot", "path": str(path), "window": payload["window"], "rows": len(tree)}), flush=True)
    return tree


def click(node):
    bounds = Atspi.Component.get_extents(node, Atspi.CoordType.SCREEN)
    current = client()
    x = current["at"][0] + bounds.x + bounds.width // 2
    y = current["at"][1] + bounds.y + bounds.height // 2
    window = "address:" + current["address"]
    hypr(f"hl.dispatch(hl.dsp.cursor.move({{x={x},y={y}}}))")
    time.sleep(0.1)
    hypr(
        "hl.dispatch(hl.dsp.send_shortcut({window="
        + json.dumps(window)
        + ',mods="",key="mouse:272"}))'
    )
    time.sleep(0.25)
    print(json.dumps({"event": "synthetic-pointer", "name": name(node), "screen": [x, y]}), flush=True)


def send_key(key, mods=""):
    window = "address:" + client()["address"]
    hypr(
        "hl.dispatch(hl.dsp.send_shortcut({window="
        + json.dumps(window)
        + ",mods="
        + json.dumps(mods)
        + ",key="
        + json.dumps(key)
        + "}))"
    )


def set_entry(target, value):
    field = exact(target)
    if not field.grab_focus():
        raise RuntimeError(f"could not focus {target}")
    time.sleep(0.18)
    send_key("a", "CTRL")
    time.sleep(0.08)
    for character in value:
        send_key(character)
        time.sleep(0.07)
    deadline = time.monotonic() + 2.0
    actual = Atspi.Text.get_text(field, 0, -1)
    while actual != value and time.monotonic() < deadline:
        time.sleep(0.05)
        actual = Atspi.Text.get_text(field, 0, -1)
    print(json.dumps({"event": "synthetic-entry", "field": target, "requested": value, "actual": actual}), flush=True)
    if actual != value:
        raise RuntimeError(f"entry mismatch: {actual!r} != {value!r}")


def resize(width, height):
    current = client()
    window = "address:" + current["address"]
    hypr(f"hl.dispatch(hl.dsp.window.resize({{window={json.dumps(window)},x={width},y={height},relative=false}}))")
    hypr(f"hl.dispatch(hl.dsp.window.move({{window={json.dumps(window)},x=100,y=100,relative=false}}))")
    time.sleep(0.8)
    current = client()
    if current["size"] != [width, height] or current["at"] != [100, 100]:
        raise RuntimeError(f"resize mismatch: {current['at']} {current['size']}")
    print(json.dumps({"event": "resize", "size": current["size"], "at": current["at"]}), flush=True)


def screenshot(label):
    current = client()
    width, height = current["size"]
    x, y = current["at"]
    path = ROOT / f"{label}.png"
    subprocess.run(["grim", "-g", f"{x},{y} {width}x{height}", str(path)], check=True)
    print(json.dumps({"event": "screenshot", "path": str(path), "size": [width, height]}), flush=True)


def main():
    command = sys.argv[1]
    if command == "snapshot":
        snapshot(sys.argv[2])
    elif command == "click":
        click(exact(sys.argv[2]))
    elif command == "set":
        set_entry(sys.argv[2], sys.argv[3])
    elif command == "resize":
        resize(int(sys.argv[2]), int(sys.argv[3]))
    elif command == "screenshot":
        screenshot(sys.argv[2])
    elif command == "key":
        send_key(sys.argv[2], sys.argv[3] if len(sys.argv) > 3 else "")
    elif command == "scroll":
        direction = sys.argv[2]
        control = "Scroll Properties upward" if direction == "up" else "Scroll Properties downward"
        for _ in range(int(sys.argv[3])):
            click(exact(control))
    elif command == "focus":
        node = exact(sys.argv[2])
        ok = node.grab_focus()
        print(json.dumps({"event": "atspi-focus", "name": name(node), "ok": bool(ok), "state": row(node)}), flush=True)
        if not ok:
            raise RuntimeError(f"could not focus {sys.argv[2]!r}")
    else:
        raise RuntimeError(f"unknown command {command!r}")


if __name__ == "__main__":
    main()
