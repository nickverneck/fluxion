#!/usr/bin/env python3
"""Save the available AT-SPI desktop tree without changing accessibility settings."""

from __future__ import annotations

import datetime as dt
import json
import subprocess
from pathlib import Path

import gi


ROOT = Path(__file__).resolve().parent
gi.require_version("Atspi", "2.0")
from gi.repository import Atspi  # noqa: E402


def command(args: list[str]) -> tuple[str, int]:
    result = subprocess.run(args, capture_output=True, text=True)
    return result.stdout.strip() or result.stderr.strip(), result.returncode


def describe(node, depth: int = 0) -> dict[str, object]:
    try:
        name = node.get_name() or ""
    except Exception:
        name = ""
    try:
        role = node.get_role_name() or ""
    except Exception:
        role = ""
    try:
        child_count = node.get_child_count()
    except Exception:
        child_count = 0
    try:
        actions = [node.get_action_name(i) for i in range(node.get_n_actions())]
    except Exception:
        actions = []
    row: dict[str, object] = {"name": name, "role": role, "child_count": child_count,
                              "actions": actions}
    if depth < 12:
        children = []
        for index in range(child_count):
            try:
                children.append(describe(node.get_child_at_index(index), depth + 1))
            except Exception as error:
                children.append({"error": repr(error), "index": index})
        if children:
            row["children"] = children
    return row


def main() -> None:
    atspi_status, atspi_rc = command([
        "gdbus", "call", "--session", "--dest", "org.a11y.Bus",
        "--object-path", "/org/a11y/bus", "--method",
        "org.freedesktop.DBus.Properties.Get", "org.a11y.Status", "IsEnabled",
    ])
    screen_reader_status, screen_reader_rc = command([
        "gdbus", "call", "--session", "--dest", "org.a11y.Bus",
        "--object-path", "/org/a11y/bus", "--method",
        "org.freedesktop.DBus.Properties.Get", "org.a11y.Status", "ScreenReaderEnabled",
    ])
    toolkit_accessibility, toolkit_rc = command([
        "gsettings", "get", "org.gnome.desktop.interface", "toolkit-accessibility",
    ])
    settings_screen_reader, settings_rc = command([
        "gsettings", "get", "org.gnome.desktop.a11y.applications", "screen-reader-enabled",
    ])

    init_result = Atspi.init()
    desktop = Atspi.get_desktop(0)
    top = [describe(desktop.get_child_at_index(i))
           for i in range(desktop.get_child_count())]

    def mentions_workbench(node: dict[str, object]) -> bool:
        label = (str(node.get("name", "")) + " " + str(node.get("role", ""))).lower()
        if "electrocad" in label or "workbench" in label:
            return True
        return any(mentions_workbench(child) for child in node.get("children", [])
                   if isinstance(child, dict))

    payload = {
        "captured_at": dt.datetime.now().astimezone().isoformat(timespec="milliseconds"),
        "atspi_init_result": int(init_result),
        "atspi_enabled_property": {"value": atspi_status, "returncode": atspi_rc},
        "screen_reader_enabled_property": {"value": screen_reader_status,
                                            "returncode": screen_reader_rc},
        "toolkit_accessibility_setting": {"value": toolkit_accessibility,
                                          "returncode": toolkit_rc},
        "screen_reader_setting": {"value": settings_screen_reader,
                                  "returncode": settings_rc},
        "desktop_tree": top,
        "workbench_accessible_node_present": any(mentions_workbench(item) for item in top),
        "note": "Read-only AT-SPI snapshot; no global accessibility setting was changed.",
    }
    (ROOT / "accessibility-state.json").write_text(
        json.dumps(payload, indent=2, ensure_ascii=False) + "\n", encoding="utf-8"
    )
    print(json.dumps({"atspi_init_result": int(init_result),
                      "top_level_applications": [x.get("name") for x in top],
                      "workbench_accessible_node_present": payload["workbench_accessible_node_present"],
                      "toolkit_accessibility": toolkit_accessibility,
                      "screen_reader": settings_screen_reader}, indent=2))


if __name__ == "__main__":
    main()
