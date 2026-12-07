#!/usr/bin/env python3
"""Compositor-routed input and capture helper for the compact overflow review."""
import datetime
import json
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent
ORIGIN = (100, 100)
LOG = ROOT / "input-log.jsonl"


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


def address():
    clients = json.loads(run(["hyprctl", "-j", "clients"], "query clients"))
    found = [client for client in clients if client.get("class") == "com.electrocad.workbench"]
    if len(found) != 1:
        raise RuntimeError(f"expected one Workbench, found {len(found)}")
    return "address:" + found[0]["address"]


def snapshot(label):
    for command, name in [
        (["hyprctl", "monitors", "-j"], f"monitor-{label}.json"),
        (["hyprctl", "clients", "-j"], f"clients-{label}.json"),
        (["hyprctl", "workspaces", "-j"], f"workspaces-{label}.json"),
        (["hyprctl", "activewindow", "-j"], f"activewindow-{label}.json"),
        (["hyprctl", "cursorpos"], f"cursor-{label}.txt"),
        (["hyprctl", "configerrors", "-j"], f"configerrors-{label}.json"),
    ]:
        (ROOT / name).write_text(run(command, f"snapshot {name}"), encoding="utf-8")


def move_cursor(x, y, label="cursor move"):
    lua(f"hl.dispatch(hl.dsp.cursor.move({{x={x},y={y}}}))", label)
    time.sleep(0.15)


def click(x, y, label):
    move_cursor(x, y, label + " cursor")
    win = json.dumps(address())
    lua(f"hl.dispatch(hl.dsp.send_key_state({{window={win},key=\"mouse:272\",state=\"down\",mods=\"\"}}))", label + " down")
    time.sleep(0.10)
    lua(f"hl.dispatch(hl.dsp.send_key_state({{window={win},key=\"mouse:272\",state=\"up\",mods=\"\"}}))", label + " up")
    time.sleep(0.35)


def key(key_name, mods="", label=None):
    win = json.dumps(address())
    key_value = json.dumps(key_name)
    mods_value = json.dumps(mods)
    lua(f"hl.dispatch(hl.dsp.send_shortcut({{window={win},key={key_value},mods={mods_value}}}))", label or f"key {mods}+{key_name}")
    time.sleep(0.25)


def resize(width, height):
    win = json.dumps(address())
    lua(f"hl.dispatch(hl.dsp.window.resize({{window={win},x={width},y={height},relative=false}}))", f"resize {width}x{height}")
    lua(f"hl.dispatch(hl.dsp.window.move({{window={win},x={ORIGIN[0]},y={ORIGIN[1]},relative=false}}))", f"move to {ORIGIN}")
    time.sleep(0.8)
    snapshot(f"{width}x{height}")


def capture(name, width, height):
    x, y = ORIGIN
    output = ROOT / name
    run(["grim", "-g", f"{x},{y} {width}x{height}", str(output)], f"capture {name}")


if __name__ == "__main__":
    if sys.argv[1] == "snapshot":
        snapshot(sys.argv[2])
    elif sys.argv[1] == "resize":
        resize(int(sys.argv[2]), int(sys.argv[3]))
    elif sys.argv[1] == "click":
        click(int(sys.argv[2]) + ORIGIN[0], int(sys.argv[3]) + ORIGIN[1], sys.argv[4])
    elif sys.argv[1] == "key":
        key(sys.argv[2], sys.argv[3] if len(sys.argv) > 3 else "")
    elif sys.argv[1] == "move":
        move_cursor(int(sys.argv[2]), int(sys.argv[3]), "move cursor")
    elif sys.argv[1] == "capture":
        capture(sys.argv[2], int(sys.argv[3]), int(sys.argv[4]))
    else:
        raise SystemExit("usage: driver.py snapshot LABEL | resize W H | click X Y LABEL | key KEY [MODS] | move X Y | capture NAME W H")
