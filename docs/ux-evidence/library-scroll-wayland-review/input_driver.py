#!/usr/bin/env python3
"""Record native Hyprland pointer control and explicitly injected wheel input."""

from __future__ import annotations

import datetime as dt
import json
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent
LOG = ROOT / "input-log.jsonl"
CLASS = "com.electrocad.workbench"


def record(event: str, **fields: object) -> None:
    item = {
        "time": dt.datetime.now().astimezone().isoformat(timespec="milliseconds"),
        "event": event,
        **fields,
    }
    with LOG.open("a", encoding="utf-8") as stream:
        stream.write(json.dumps(item, ensure_ascii=False) + "\n")


def run(args: list[str], label: str, check: bool = True) -> str:
    result = subprocess.run(args, capture_output=True, text=True)
    record("command", label=label, args=args, returncode=result.returncode,
           stdout=result.stdout.strip(), stderr=result.stderr.strip())
    if check and result.returncode:
        raise RuntimeError(f"{label} failed: {result.stderr or result.stdout}")
    return result.stdout.strip()


def lua(code: str, label: str) -> str:
    return run(["hyprctl", "eval", code], label)


def clients() -> list[dict[str, object]]:
    return json.loads(run(["hyprctl", "clients", "-j"], "query Hyprland clients"))


def app() -> dict[str, object]:
    found = [client for client in clients() if client.get("class") == CLASS]
    if len(found) != 1:
        raise RuntimeError(f"expected one Workbench client, found {len(found)}")
    return found[0]


def snapshot(label: str) -> None:
    values = {}
    for command in ("activeworkspace", "activewindow", "clients", "devices",
                    "monitors", "workspaces", "configerrors"):
        suffix = ["-j"] if command != "activewindow" else ["-j"]
        values[command] = json.loads(
            run(["hyprctl", command, *suffix], f"snapshot {label}: {command}")
        )
    values["cursor"] = run(["hyprctl", "cursorpos"], f"snapshot {label}: cursor")
    (ROOT / f"window-state-{label}.json").write_text(
        json.dumps(values, indent=2, ensure_ascii=False) + "\n", encoding="utf-8"
    )


def resize(width: int, height: int) -> None:
    window = "address:" + str(app()["address"])
    lua(f'hl.dispatch(hl.dsp.window.resize({{window="{window}",x={width},y={height},relative=false}}))',
        f"resize Workbench to {width}x{height}")
    lua(f'hl.dispatch(hl.dsp.window.move({{window="{window}",x=100,y=100,relative=false}}))',
        "move Workbench to (100,100)")
    time.sleep(0.7)
    current = app()
    if current.get("size") != [width, height] or current.get("at") != [100, 100]:
        raise RuntimeError(f"requested {width}x{height} at (100,100), got {current}")
    record("window-geometry", method="Hyprland Lua window.resize/window.move",
           width=width, height=height, client=current)


def move_cursor(x: int, y: int, label: str) -> None:
    lua(f"hl.dispatch(hl.dsp.cursor.move({{x={x},y={y}}}))", label)
    time.sleep(0.12)


def click_at(local_x: int, local_y: int, label: str) -> None:
    client = app()
    x, y = client["at"]
    address = json.dumps("address:" + str(client["address"]))
    move_cursor(int(x) + local_x, int(y) + local_y, label + " cursor")
    method = "Hyprland Lua send_key_state mouse:272 down/up"
    lua(f"hl.dispatch(hl.dsp.send_key_state({{window={address},key=\"mouse:272\",state=\"down\",mods=\"\"}}))",
        label + " left button down")
    time.sleep(0.08)
    lua(f"hl.dispatch(hl.dsp.send_key_state({{window={address},key=\"mouse:272\",state=\"up\",mods=\"\"}}))",
        label + " left button up")
    time.sleep(0.28)
    record("pointer-click", label=label, local=[local_x, local_y],
           global_position=[int(x) + local_x, int(y) + local_y], method=method)


def capture(label: str) -> None:
    client = app()
    x, y = client["at"]
    width, height = client["size"]
    path = ROOT / f"{label}.png"
    run(["grim", "-g", f"{x},{y} {width}x{height}", str(path)],
        f"capture {label}")


def main() -> None:
    print("This module supplies Hyprland and capture helpers; use virtual_wheel.py for wheel input.")
    if len(sys.argv) != 1:
        raise SystemExit(2)


if __name__ == "__main__":
    main()
