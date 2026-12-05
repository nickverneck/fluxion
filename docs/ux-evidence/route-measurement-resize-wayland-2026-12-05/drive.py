#!/usr/bin/env python3
import datetime
import json
import subprocess
import sys
import time
from pathlib import Path

OUT = Path(__file__).resolve().parent
WINDOW = "address:0x556bfb05b960"
ORIGIN = (100, 100)
LOG = OUT / "input-log.txt"

def log(text):
    with LOG.open("a", encoding="utf-8") as stream:
        stream.write(datetime.datetime.now().astimezone().isoformat(timespec="milliseconds") + " " + text + "\n")

def lua(code, label):
    log(f"hyprctl eval {label}: {code}")
    result = subprocess.run(["hyprctl", "eval", code], text=True, capture_output=True)
    output = (result.stdout + result.stderr).strip()
    log(f"  result={output}")
    if result.returncode or result.stdout.strip() != "ok":
        raise RuntimeError(output)

def move(x, y, label="pointer move"):
    lua(f"hl.dispatch(hl.dsp.cursor.move({{x={x},y={y}}}))", f"{label} global ({x},{y})")
    time.sleep(.12)

def click(x, y, label="left click"):
    move(x, y, label + " target")
    lua(f'hl.dispatch(hl.dsp.send_key_state({{window="{WINDOW}",key="mouse:272",state="down",mods=""}}))', label + " down")
    time.sleep(.12)
    lua(f'hl.dispatch(hl.dsp.send_key_state({{window="{WINDOW}",key="mouse:272",state="up",mods=""}}))', label + " up")
    time.sleep(.4)

def key(key_name, mods="", label=None):
    lua('hl.dispatch(hl.dsp.send_shortcut({window="' + WINDOW + '",key=' + json.dumps(key_name) + ',mods=' + json.dumps(mods) + '}))', label or f"key {mods}+{key_name}")
    time.sleep(.12)

def type_text(value):
    for character in value:
        if character == "/": key("slash")
        elif character == ".": key("period")
        elif character == "-": key("minus")
        elif character == "_": key("minus", "SHIFT")
        elif character == " ": key("space")
        elif character.isupper(): key(character.lower(), "SHIFT")
        else: key(character)

def resize(width, height):
    lua(f'hl.dispatch(hl.dsp.window.resize({{window="{WINDOW}",x={width},y={height},relative=false}}))', f"resize {width}x{height}")
    lua(f'hl.dispatch(hl.dsp.window.move({{window="{WINDOW}",x={ORIGIN[0]},y={ORIGIN[1]},relative=false}}))', f"move window to {ORIGIN}")
    time.sleep(1)
    client = app_client()
    if client["size"] != [width, height] or client["at"] != list(ORIGIN):
        raise RuntimeError(f"window geometry mismatch: {client}")
    log(f"verified client geometry {client['at']} {client['size']}")

def app_client():
    clients = json.loads(subprocess.check_output(["hyprctl", "clients", "-j"], text=True))
    return next(client for client in clients if client["address"] == WINDOW.removeprefix("address:"))

def capture(name, width, height):
    x, y = ORIGIN
    path = OUT / name
    subprocess.run(["grim", "-g", f"{x},{y} {width}x{height}", str(path)], check=True)
    log(f"screenshot {name}; global origin {x},{y}; logical size {width}x{height}")

def main():
    command = sys.argv[1]
    if command == "click": click(int(sys.argv[2]), int(sys.argv[3]), " ".join(sys.argv[4:]))
    elif command == "key": key(sys.argv[2], sys.argv[3] if len(sys.argv) > 3 else "")
    elif command == "type": type_text(sys.argv[2])
    elif command == "resize": resize(int(sys.argv[2]), int(sys.argv[3]))
    elif command == "capture": capture(sys.argv[2], int(sys.argv[3]), int(sys.argv[4]))
    elif command == "info": print(json.dumps(app_client(), indent=2))
    else: raise SystemExit(f"unknown command {command}")

if __name__ == "__main__": main()
