#!/usr/bin/env python3
"""Capture compositor state snapshots for the route-separation retry."""
import json
import subprocess
import sys
from pathlib import Path

OUT = Path(__file__).resolve().parent
PREFIX = sys.argv[1] if len(sys.argv) > 1 else "baseline"


def command(args):
    return subprocess.check_output(args, text=True).strip()


def save_json(name, args):
    value = json.loads(command(args))
    (OUT / f"{PREFIX}-{name}.json").write_text(
        json.dumps(value, indent=2, sort_keys=True) + "\n", encoding="utf-8"
    )


save_json("activeworkspace", ["hyprctl", "-j", "activeworkspace"])
save_json("activewindow", ["hyprctl", "-j", "activewindow"])
save_json("clients", ["hyprctl", "-j", "clients"])
save_json("monitors", ["hyprctl", "-j", "monitors"])
save_json("devices", ["hyprctl", "-j", "devices"])
save_json("configerrors", ["hyprctl", "-j", "configerrors"])
(OUT / f"{PREFIX}-cursor.txt").write_text(
    command(["hyprctl", "cursorpos"]) + "\n", encoding="utf-8"
)
(OUT / f"{PREFIX}-hyprland-config.sha256").write_text(
    command(["sha256sum", "/home/nick/.config/hypr/hyprland.conf"]) + "\n",
    encoding="utf-8",
)
print(f"captured {PREFIX} state")
