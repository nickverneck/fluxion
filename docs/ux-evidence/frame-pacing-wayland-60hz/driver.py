#!/usr/bin/env python3
"""Bounded native-Wayland pointer gesture for the frame-diagnostics hook."""

import datetime
import json
import subprocess
import sys
import time
from pathlib import Path

OUT = Path(__file__).resolve().parent
WINDOW_CLASS = "com.electrocad.workbench"
ORIGIN = (100, 100)


def run(args):
    return subprocess.check_output(args, text=True).strip()


def stamp():
    return datetime.datetime.now().astimezone().isoformat(timespec="milliseconds")


def log(event, **fields):
    row = {"at": stamp(), "event": event, **fields}
    with (OUT / "input-log.jsonl").open("a", encoding="utf-8") as stream:
        stream.write(json.dumps(row, ensure_ascii=False) + "\n")


def client():
    clients = json.loads(run(["hyprctl", "clients", "-j"]))
    matches = [item for item in clients if item.get("class") == WINDOW_CLASS]
    if len(matches) != 1:
        raise RuntimeError(f"expected one Workbench window, got {len(matches)}")
    item = matches[0]
    if item.get("xwayland"):
        raise RuntimeError("Workbench is running through Xwayland")
    if item.get("at") != list(ORIGIN):
        raise RuntimeError(f"unexpected client origin: {item}")
    return item


def lua(code, label):
    result = run(["hyprctl", "eval", code])
    log("hypr-eval", label=label, code=code, result=result)
    if result != "ok":
        raise RuntimeError(f"Hyprland eval failed: {result}")


def gesture(size_label):
    info = client()
    expected_size = [int(part) for part in size_label.split("x")]
    if info.get("size") != expected_size:
        raise RuntimeError(f"expected {expected_size} client, got {info}")
    address = f"address:{info['address']}"
    local_start_x = 230 if expected_size[0] == 1000 else 300
    start = (info["at"][0] + local_start_x, info["at"][1] + 165)
    end = (start[0] + 280, start[1])
    steps = 160
    interval_s = 0.030
    log(
        "gesture-start",
        size=size_label,
        origin=info["at"],
        client_size=info["size"],
        xwayland=info["xwayland"],
        start=start,
        end=end,
        steps=steps,
        requested_interval_seconds=interval_s,
    )
    lua(f"hl.dispatch(hl.dsp.cursor.move({{x={start[0]},y={start[1]}}}))", "cursor to canvas start")
    time.sleep(0.15)
    lua(
        "hl.dispatch(hl.dsp.send_key_state({window="
        + json.dumps(address)
        + ',key="mouse:272",state="down",mods=""}))',
        "left-button down",
    )
    started = time.monotonic()
    for index in range(1, steps + 1):
        x = round(start[0] + (end[0] - start[0]) * index / steps)
        y = round(start[1] + (end[1] - start[1]) * index / steps)
        lua(f"hl.dispatch(hl.dsp.cursor.move({{x={x},y={y}}}))", f"drag step {index}")
        if index % 20 == 0:
            log("gesture-progress", step=index, point=[x, y])
        time.sleep(interval_s)
    elapsed = time.monotonic() - started
    lua(
        "hl.dispatch(hl.dsp.send_key_state({window="
        + json.dumps(address)
        + ',key="mouse:272",state="up",mods=""}))',
        "left-button up",
    )
    time.sleep(0.5)
    after = client()
    if after.get("size") != expected_size or after.get("at") != list(ORIGIN):
        raise RuntimeError(f"client moved/resized during gesture: {after}")
    log("gesture-end", elapsed_seconds=elapsed, client_after=after)


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit("usage: driver.py WIDTHxHEIGHT")
    gesture(sys.argv[1])
