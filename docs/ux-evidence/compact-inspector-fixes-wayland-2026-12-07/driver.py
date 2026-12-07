#!/usr/bin/env python3
"""Hyprland-only input, state snapshots, and window captures for the UX review."""
import datetime
import json
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent
LOG = ROOT / "input-log.jsonl"
CLASS = "com.electrocad.workbench"

def record(label, **data):
    payload = {"time": datetime.datetime.now().astimezone().isoformat(timespec="milliseconds"), "label": label, **data}
    with LOG.open("a", encoding="utf-8") as stream:
        stream.write(json.dumps(payload, ensure_ascii=False) + "\n")

def run(args, label, check=True):
    result = subprocess.run(args, capture_output=True, text=True)
    record(label, args=args, returncode=result.returncode, stdout=result.stdout.strip(), stderr=result.stderr.strip())
    if check and result.returncode:
        raise RuntimeError(f"{label} failed: {result.stderr or result.stdout}")
    return result.stdout.strip()

def lua(code, label):
    return run(["hyprctl", "eval", code], label)

def clients():
    return json.loads(run(["hyprctl", "clients", "-j"], "query clients"))

def app():
    found = [client for client in clients() if client.get("class") == CLASS]
    if len(found) != 1:
        raise RuntimeError(f"expected one Workbench client, found {len(found)}")
    return found[0]

def snapshot(label):
    for command, name in [
        (["hyprctl", "monitors", "-j"], f"monitors-{label}.json"),
        (["hyprctl", "clients", "-j"], f"clients-{label}.json"),
        (["hyprctl", "workspaces", "-j"], f"workspaces-{label}.json"),
        (["hyprctl", "activeworkspace", "-j"], f"activeworkspace-{label}.json"),
        (["hyprctl", "activewindow", "-j"], f"activewindow-{label}.json"),
        (["hyprctl", "cursorpos"], f"cursor-{label}.txt"),
        (["hyprctl", "configerrors", "-j"], f"configerrors-{label}.json"),
    ]:
        (ROOT / name).write_text(run(command, f"snapshot {name}"), encoding="utf-8")

def move_cursor(x, y, label="cursor move"):
    lua(f"hl.dispatch(hl.dsp.cursor.move({{x={x},y={y}}}))", label)
    time.sleep(0.12)

def move_relative(x, y, label="move within Workbench"):
    c = app()
    px, py = c["at"]
    move_cursor(px + x, py + y, label)

def click(x, y, label):
    c = app()
    px, py = c["at"]
    move_cursor(px + x, py + y, label + " cursor")
    window = json.dumps("address:" + c["address"])
    lua(f"hl.dispatch(hl.dsp.send_key_state({{window={window},key=\"mouse:272\",state=\"down\",mods=\"\"}}))", label + " down")
    time.sleep(0.08)
    lua(f"hl.dispatch(hl.dsp.send_key_state({{window={window},key=\"mouse:272\",state=\"up\",mods=\"\"}}))", label + " up")
    time.sleep(0.28)

def key(key_name, mods="", label=None):
    c = app()
    window = json.dumps("address:" + c["address"])
    keyv, modsv = json.dumps(key_name), json.dumps(mods)
    lua(f"hl.dispatch(hl.dsp.send_shortcut({{window={window},key={keyv},mods={modsv}}}))", label or f"key {mods}+{key_name}")
    time.sleep(0.22)

def resize(width, height):
    c = app()
    window = json.dumps("address:" + c["address"])
    lua(f"hl.dispatch(hl.dsp.window.resize({{window={window},x={width},y={height},relative=false}}))", f"resize {width}x{height}")
    time.sleep(0.7)
    current = app()
    if current.get("size") != [width, height]:
        raise RuntimeError(f"requested {width}x{height}, got {current.get('size')}")
    snapshot(f"{width}x{height}")

def capture(name):
    c = app()
    x, y = c["at"]
    width, height = c["size"]
    run(["grim", "-g", f"{x},{y} {width}x{height}", str(ROOT / name)], f"capture {name}")

if __name__ == "__main__":
    op = sys.argv[1]
    if op == "snapshot": snapshot(sys.argv[2])
    elif op == "click": click(int(sys.argv[2]), int(sys.argv[3]), sys.argv[4])
    elif op == "key": key(sys.argv[2], sys.argv[3] if len(sys.argv) > 3 else "")
    elif op == "move": move_cursor(int(sys.argv[2]), int(sys.argv[3]), "move cursor")
    elif op == "move-relative": move_relative(int(sys.argv[2]), int(sys.argv[3]))
    elif op == "resize": resize(int(sys.argv[2]), int(sys.argv[3]))
    elif op == "capture": capture(sys.argv[2])
    else: raise SystemExit("usage: driver.py snapshot LABEL | click X Y LABEL | key KEY [MODS] | move X Y | move-relative X Y | resize W H | capture NAME")
