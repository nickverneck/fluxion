#!/usr/bin/env python3
"""Compare the pre-launch desktop baseline with the restored desktop."""

from __future__ import annotations

import json
from pathlib import Path

ROOT = Path(__file__).resolve().parent


def load(name: str):
    return json.loads((ROOT / name).read_text(encoding="utf-8"))


def normalized_clients(rows):
    return sorted(({
        "class": row["class"],
        "address": row["address"],
        "workspace": row["workspace"]["id"],
        "at": row["at"],
        "size": row["size"],
        "floating": row["floating"],
        "pid": row["pid"],
        "xwayland": row["xwayland"],
    } for row in rows), key=lambda row: row["class"])


before = load("desktop-clients-before.json")
after = load("desktop-clients-after.json")
active_before = load("active-workspace-before.json")
active_after = load("active-workspace-after.json")
active_window_after = load("active-window-after.json")
workspaces_after = load("workspaces-after.json")
devices_after = load("devices-after.json")
cursor_after = (ROOT / "cursor-after.txt").read_text(encoding="utf-8").strip()
processes_after = (ROOT / "processes-and-virtual-input-after.txt").read_text(encoding="utf-8")

normalized_before = normalized_clients(before)
normalized_after = normalized_clients(after)
baseline_workspace_ids = sorted({row["workspace"]["id"] for row in before})
restored_workspace_ids = sorted(workspace["id"] for workspace in workspaces_after)
virtual_device_listed = any(
    "ElectroCAD UX Critic Virtual Wheel".lower() in mouse.get("name", "").lower()
    for mouse in devices_after.get("mice", [])
)
workbench_client_present = any(row.get("class") == "com.electrocad.workbench" for row in after)

checks = {
    "baseline_clients": normalized_before,
    "restored_clients": normalized_after,
    "client_geometry_and_workspaces_identical": normalized_before == normalized_after,
    "baseline_active_workspace_id": active_before["id"],
    "restored_active_workspace_id": active_after["id"],
    "active_workspace_restored": active_before["id"] == active_after["id"] == 2,
    "baseline_last_window_address": active_before["lastwindow"],
    "restored_active_window": {
        "address": active_window_after["address"],
        "class": active_window_after["class"],
        "pid": active_window_after["pid"],
    },
    "original_chrome_focused": active_window_after["address"] == active_before["lastwindow"],
    "baseline_workspace_ids_from_clients": baseline_workspace_ids,
    "restored_workspace_ids": restored_workspace_ids,
    "temporary_workspace_removed": restored_workspace_ids == baseline_workspace_ids,
    "cursor_after": cursor_after,
    "cursor_restored_to_353_294": cursor_after == "353, 294",
    "workbench_client_present_after": workbench_client_present,
    "virtual_wheel_present_in_hyprland_devices_after": virtual_device_listed,
    "workbench_process_or_virtual_device_search_output": processes_after,
}
checks["all_restoration_checks_pass"] = all((
    checks["client_geometry_and_workspaces_identical"],
    checks["active_workspace_restored"],
    checks["original_chrome_focused"],
    checks["temporary_workspace_removed"],
    checks["cursor_restored_to_353_294"],
    not checks["workbench_client_present_after"],
    not checks["virtual_wheel_present_in_hyprland_devices_after"],
))
(ROOT / "restoration-checks.json").write_text(
    json.dumps(checks, indent=2, ensure_ascii=False) + "\n", encoding="utf-8"
)
print(json.dumps(checks, indent=2, ensure_ascii=False))
