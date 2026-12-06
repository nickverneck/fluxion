#!/usr/bin/env python3
"""Small live Wayland/AT-SPI driver for the current-head Workbench review."""
import datetime
import json
import subprocess
import sys
import time
from pathlib import Path

import gi
gi.require_version("Atspi", "2.0")
from gi.repository import Atspi

ROOT = Path(__file__).resolve().parent
CLASS = "com.electrocad.workbench"
Atspi.init()


def log(event, **data):
    row = {"at": datetime.datetime.now().astimezone().isoformat(timespec="milliseconds"), "event": event, **data}
    with (ROOT / "input-log.jsonl").open("a", encoding="utf-8") as stream:
        stream.write(json.dumps(row, ensure_ascii=False) + "\n")
    print(json.dumps(row, ensure_ascii=False), flush=True)


def hypr(code):
    result = subprocess.run(["hyprctl", "eval", code], text=True, capture_output=True)
    output = (result.stdout + result.stderr).strip()
    if result.returncode or result.stdout.strip() != "ok":
        raise RuntimeError(output)
    return output


def client():
    rows = json.loads(subprocess.check_output(["hyprctl", "clients", "-j"], text=True))
    return next(row for row in rows if row.get("class") == CLASS)


def app():
    pid = client()["pid"]
    desktop = Atspi.get_desktop(0)
    for i in range(desktop.get_child_count()):
        node = desktop.get_child_at_index(i)
        if node:
            try:
                if node.get_process_id() == pid:
                    return node
            except Exception:
                pass
    raise RuntimeError(f"Workbench PID {pid} is absent from AT-SPI tree")


def walk(node):
    yield node
    for i in range(node.get_child_count()):
        child = node.get_child_at_index(i)
        if child:
            yield from walk(child)


def nodes():
    return list(walk(app()))


def name(node):
    try:
        return node.get_name() or ""
    except Exception:
        return ""


def row(node):
    states = node.get_state_set()
    result = {
        "name": name(node),
        "role": node.get_role_name(),
        "focused": states.contains(Atspi.StateType.FOCUSED),
        "focusable": states.contains(Atspi.StateType.FOCUSABLE),
        "enabled": states.contains(Atspi.StateType.ENABLED),
        "showing": states.contains(Atspi.StateType.SHOWING),
        "selected": states.contains(Atspi.StateType.SELECTED),
    }
    try:
        bounds = Atspi.Component.get_extents(node, Atspi.CoordType.SCREEN)
        result["extents"] = [bounds.x, bounds.y, bounds.width, bounds.height]
    except Exception:
        pass
    try:
        desc = node.get_description()
        if desc:
            result["description"] = desc
    except Exception:
        pass
    return result


def match(target):
    for node in nodes():
        if name(node) == target:
            return node
    raise RuntimeError(f"missing AT-SPI node {target!r}")


def snapshot(label):
    data = [row(node) for node in nodes() if name(node)]
    output = {"label": label, "window": client(), "nodes": data}
    (ROOT / f"{label}.json").write_text(json.dumps(output, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    log("snapshot", label=label, node_count=len(data), client=client())


def click(target):
    node = match(target)
    count = node.get_n_actions()
    ok = count > 0 and node.do_action(0)
    log("atspi-action", target=target, action_count=count, ok=bool(ok), node=row(node))
    if not ok:
        raise RuntimeError(f"AT-SPI action failed for {target!r}")
    time.sleep(.4)


def key(key_name, mods=""):
    address = "address:" + client()["address"]
    code = "hl.dispatch(hl.dsp.send_shortcut({window=" + json.dumps(address) + ",key=" + json.dumps(key_name) + ",mods=" + json.dumps(mods) + "}))"
    hypr(code)
    log("key", key=key_name, mods=mods, window=address)
    time.sleep(.12)


def pointer_click(local_x, local_y, label="canvas click"):
    current = client()
    x = current["at"][0] + local_x
    y = current["at"][1] + local_y
    address = "address:" + current["address"]
    hypr(f"hl.dispatch(hl.dsp.cursor.move({{x={x},y={y}}}))")
    time.sleep(.15)
    for state in ("down", "up"):
        hypr("hl.dispatch(hl.dsp.send_key_state({window=" + json.dumps(address) + ',key="mouse:272",state=' + json.dumps(state) + ',mods=""}))')
        time.sleep(.12)
    log("pointer-click", label=label, local=[local_x, local_y], global_=[x, y], window=address)
    time.sleep(.5)


def type_text(value):
    for char in value:
        if char == " ": key("space")
        elif char == "/": key("slash")
        elif char == ".": key("period")
        elif char == "-": key("minus")
        elif char == "_": key("minus", "SHIFT")
        elif char == ":": key("semicolon", "SHIFT")
        elif char.isupper(): key(char.lower(), "SHIFT")
        else: key(char)


def replace_at(local_x, local_y, value, label="replace text"):
    pointer_click(local_x, local_y, label + " focus")
    key("a", "CTRL")
    type_text(value)
    log("replace-text", label=label, local=[local_x, local_y], value=value)


def resize(width, height):
    address = "address:" + client()["address"]
    hypr("hl.dispatch(hl.dsp.window.resize({window=" + json.dumps(address) + f",x={width},y={height},relative=false}}))")
    hypr("hl.dispatch(hl.dsp.window.move({window=" + json.dumps(address) + ",x=100,y=100,relative=false}))")
    time.sleep(.7)
    current = client()
    if current["size"] != [width, height] or current["at"] != [100, 100] or current["xwayland"]:
        raise RuntimeError(f"unexpected geometry/backend: {current}")
    log("resize", client=current)


def capture(label):
    current = client()
    path = ROOT / f"{label}.png"
    subprocess.run(["grim", "-g", f"{current['at'][0]},{current['at'][1]} {current['size'][0]}x{current['size'][1]}", str(path)], check=True)
    log("screenshot", label=label, path=str(path), client=current)


if __name__ == "__main__":
    command = sys.argv[1]
    if command == "snapshot": snapshot(sys.argv[2])
    elif command == "click": click(sys.argv[2])
    elif command == "key": key(sys.argv[2], sys.argv[3] if len(sys.argv) > 3 else "")
    elif command == "pointer-click": pointer_click(int(sys.argv[2]), int(sys.argv[3]), " ".join(sys.argv[4:]))
    elif command == "replace": replace_at(int(sys.argv[2]), int(sys.argv[3]), sys.argv[4], " ".join(sys.argv[5:]))
    elif command == "type": type_text(sys.argv[2])
    elif command == "resize": resize(int(sys.argv[2]), int(sys.argv[3]))
    elif command == "capture": capture(sys.argv[2])
    elif command == "client": print(json.dumps(client(), indent=2))
    elif command == "nodes": print(json.dumps([row(node) for node in nodes() if name(node)], indent=2, ensure_ascii=False))
    else: raise SystemExit("unknown command")
