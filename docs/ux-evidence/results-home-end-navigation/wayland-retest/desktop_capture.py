#!/usr/bin/env python3
import json
import subprocess
import sys
from datetime import datetime
from pathlib import Path

OUT = Path(__file__).resolve().parent


def command(args):
    try:
        return subprocess.check_output(args, text=True, stderr=subprocess.STDOUT).strip()
    except Exception as error:
        return f"ERROR: {error}"


def json_command(args):
    try:
        return json.loads(command(args))
    except Exception as error:
        return {"error": str(error)}


def main():
    clients = json_command(["hyprctl", "-j", "clients"])
    data = {
        "captured_at": datetime.now().astimezone().isoformat(timespec="seconds"),
        "hypr_version": command(["hyprctl", "version"]),
        "clients": clients,
        "active_workspace": json_command(["hyprctl", "-j", "activeworkspace"]),
        "active_window": json_command(["hyprctl", "-j", "activewindow"]),
        "cursor": command(["hyprctl", "cursorpos"]),
        "monitors": json_command(["hyprctl", "-j", "monitors"]),
        "toolkit_accessibility": command([
            "gsettings", "get", "org.gnome.desktop.interface", "toolkit-accessibility"
        ]),
        "screen_reader": command([
            "gsettings", "get", "org.gnome.desktop.a11y.applications", "screen-reader-enabled"
        ]),
        "atspi_enabled": command([
            "gdbus", "call", "--session", "--dest", "org.a11y.Bus",
            "--object-path", "/org/a11y/bus", "--method", "org.freedesktop.DBus.Properties.Get", "org.a11y.Status", "IsEnabled"
        ]),
        "atspi_enabled_dconf": command(["dconf", "read", "/org/a11y/bus/IsEnabled"]),
    }
    filename = sys.argv[1] if len(sys.argv) > 1 else "desktop-before.json"
    (OUT / filename).write_text(json.dumps(data, indent=2, ensure_ascii=False) + "\n")
    print(filename)


if __name__ == "__main__":
    main()
