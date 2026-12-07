#!/usr/bin/env python3
"""Capture matched native Workbench screenshots for the Vec and array variants."""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import subprocess
import time
from pathlib import Path


ROOT = Path(__file__).resolve().parents[3]
APP_CLASS = "com.electrocad.workbench"
_ATSPI = None


def run(args: list[str], *, timeout: float = 8) -> str:
    result = subprocess.run(args, check=False, capture_output=True, text=True, timeout=timeout)
    if result.returncode:
        raise RuntimeError(f"{args} failed: {result.stdout}\n{result.stderr}")
    return result.stdout.strip()


def atspi_enabled() -> bool:
    output = run(
        [
            "gdbus",
            "call",
            "--session",
            "--dest",
            "org.a11y.Bus",
            "--object-path",
            "/org/a11y/bus",
            "--method",
            "org.freedesktop.DBus.Properties.Get",
            "org.a11y.Status",
            "IsEnabled",
        ]
    ).lower()
    if "<true>" in output:
        return True
    if "<false>" in output:
        return False
    raise RuntimeError(f"could not parse AT-SPI enabled state: {output}")


def set_atspi_enabled(enabled: bool) -> None:
    run(
        [
            "gdbus",
            "call",
            "--session",
            "--dest",
            "org.a11y.Bus",
            "--object-path",
            "/org/a11y/bus",
            "--method",
            "org.freedesktop.DBus.Properties.Set",
            "org.a11y.Status",
            "IsEnabled",
            f"<{str(enabled).lower()}>",
        ]
    )


def atspi_api():
    global _ATSPI
    if _ATSPI is not None:
        return _ATSPI
    try:
        import gi

        gi.require_version("Atspi", "2.0")
        from gi.repository import Atspi
    except (ImportError, ValueError) as error:
        raise RuntimeError(
            "AT-SPI capture is required to label a hierarchy screenshot, "
            f"but the Python Atspi binding is unavailable: {error}"
        ) from error
    Atspi.init()
    _ATSPI = Atspi
    return _ATSPI


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as source:
        for block in iter(lambda: source.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def hypr_eval(expression: str) -> None:
    output = run(["hyprctl", "eval", expression])
    if output.startswith("error:"):
        raise RuntimeError(output)


def clients() -> list[dict]:
    return json.loads(run(["hyprctl", "clients", "-j"]))


def app_client(pid: int) -> dict | None:
    return next(
        (
            client
            for client in clients()
            if client.get("class") == APP_CLASS and client.get("pid") == pid
        ),
        None,
    )


def snapshot_desktop() -> dict:
    return {
        "workspaces": json.loads(run(["hyprctl", "workspaces", "-j"])),
        "clients": clients(),
        "active_workspace": json.loads(run(["hyprctl", "activeworkspace", "-j"])),
        "active_window": json.loads(run(["hyprctl", "activewindow", "-j"])),
        "cursor": json.loads(run(["hyprctl", "cursorpos", "-j"])),
    }


def restore_desktop(snapshot: dict) -> list[str]:
    errors = []
    for action, expression in restoration_dispatches(snapshot):
        try:
            hypr_eval(expression)
        except Exception as error:
            errors.append(f"{action}: {error}")
    return errors


def restoration_dispatches(snapshot: dict) -> list[tuple[str, str]]:
    """Return ordered Hyprland Lua dispatches, keeping cursor last after focus attempts."""
    commands = [
        (
            "disable_window_rule",
            "if ElectroCADVariantUiRule then "
            "ElectroCADVariantUiRule:set_enabled(false) end",
        )
    ]
    workspace = snapshot["active_workspace"].get("name", "1")
    workspace_literal = json.dumps(str(workspace))
    commands.append(
        (
            "focus_workspace",
            f"hl.dispatch(hl.dsp.focus({{workspace={workspace_literal}}}))",
        )
    )
    address = snapshot.get("active_window", {}).get("address")
    if address and address != "0x0":
        window_literal = json.dumps(f"address:{address}")
        commands.append(
            (
                "focus_window",
                f"hl.dispatch(hl.dsp.focus({{window={window_literal}}}))",
            )
        )
    cursor = snapshot["cursor"]
    commands.append(
        (
            "restore_cursor",
            "hl.dispatch(hl.dsp.cursor.move({"
            f"x={cursor['x']},y={cursor['y']}}}))",
        )
    )
    return commands


def state_contains(node, atspi, state: str) -> bool:
    return node.get_state_set().contains(getattr(atspi.StateType, state))


def accessible_nodes_for_process(pid: int, atspi) -> list[object]:
    desktop = atspi.get_desktop(0)
    app = None
    for index in range(desktop.get_child_count()):
        candidate = desktop.get_child_at_index(index)
        if candidate is None:
            continue
        try:
            if candidate.get_process_id() == pid:
                app = candidate
                break
        except Exception:
            continue
    if app is None:
        raise RuntimeError(f"Workbench pid {pid} is unavailable from the AT-SPI desktop")

    nodes: list[object] = []
    pending = [app]
    while pending:
        node = pending.pop()
        nodes.append(node)
        for index in range(node.get_child_count()):
            child = node.get_child_at_index(index)
            if child is not None:
                pending.append(child)
    return nodes


def verify_selection_snapshot(nodes: list[dict], requested_role: str) -> dict:
    """Validate a serialized AT-SPI tree, also usable for non-GUI checks."""
    selected = [
        node
        for node in nodes
        if node.get("role") == "tree item" and node.get("selected") is True
    ]
    if len(selected) != 1:
        raise RuntimeError(
            f"expected exactly one selected hierarchy TreeItem, found "
            f"{[node.get('name') for node in selected]}"
        )
    item = selected[0]
    observed_role = item.get("name", "").split(":", 1)[0].strip()
    if observed_role != requested_role:
        raise RuntimeError(
            f"requested {requested_role!r}, but selected TreeItem is "
            f"{item.get('name')!r} ({observed_role!r})"
        )
    inspector_title = f"Properties for {observed_role}"
    matching_inspectors = [
        node for node in nodes if node.get("name") == inspector_title
    ]
    if len(matching_inspectors) != 1:
        raise RuntimeError(
            f"expected one matching inspector heading {inspector_title!r}, "
            f"found {len(matching_inspectors)}"
        )
    return {
        "requested_role": requested_role,
        "observed_role": observed_role,
        "selected_tree_item": item,
        "inspector_title": inspector_title,
    }


def verify_live_selection(pid: int, requested_role: str, atspi) -> dict:
    rows = []
    nodes = accessible_nodes_for_process(pid, atspi)
    for node in nodes:
        if node.get_role_name() != "tree item":
            continue
        states = node.get_state_set()
        if not states.contains(atspi.StateType.SELECTED):
            continue
        bounds = atspi.Component.get_extents(node, atspi.CoordType.SCREEN)
        rows.append(
            {
                "name": node.get_name() or "",
                "role": "tree item",
                "selected": True,
                "focused": states.contains(atspi.StateType.FOCUSED),
                "showing": states.contains(atspi.StateType.SHOWING),
                "focusable": states.contains(atspi.StateType.FOCUSABLE),
                "extents": [bounds.x, bounds.y, bounds.width, bounds.height],
            }
        )
    for node in nodes:
        name = node.get_name() or ""
        if name == f"Properties for {requested_role}":
            rows.append({"name": name, "role": node.get_role_name()})
    return verify_selection_snapshot(rows, requested_role)


def verify_desktop_restored(snapshot: dict, final: dict) -> None:
    expected_workspace = snapshot["active_workspace"].get("name")
    actual_workspace = final["active_workspace"].get("name")
    if actual_workspace != expected_workspace:
        raise RuntimeError(
            f"active workspace was not restored: {expected_workspace} -> {actual_workspace}"
        )
    if final["cursor"] != snapshot["cursor"]:
        raise RuntimeError(f"cursor position was not restored: {final['cursor']}")
    expected_window = snapshot.get("active_window", {}).get("address")
    actual_window = final.get("active_window", {}).get("address")
    if expected_window and expected_window != "0x0" and actual_window != expected_window:
        raise RuntimeError(f"focused window was not restored: {expected_window} -> {actual_window}")
    original_clients = sorted(
        (item.get("class"), item.get("title"), item.get("address"))
        for item in snapshot["clients"]
        if item.get("class") != APP_CLASS
    )
    final_clients = sorted(
        (item.get("class"), item.get("title"), item.get("address"))
        for item in final["clients"]
        if item.get("class") != APP_CLASS
    )
    if original_clients != final_clients:
        raise RuntimeError("desktop clients differ after temporary Workbench capture")
    if "atspi_enabled" in snapshot or "atspi_enabled" in final:
        if final.get("atspi_enabled") != snapshot.get("atspi_enabled"):
            raise RuntimeError("AT-SPI enabled setting was not restored")


def set_size_rule(width: int, height: int) -> None:
    hypr_eval(
        f'''if ElectroCADVariantUiRule then
  ElectroCADVariantUiRule:set_enabled(false)
end
ElectroCADVariantUiRule = hl.window_rule({{
  name = "electrocad-variant-ui-{width}",
  match = {{ class = "{APP_CLASS}" }},
  float = true,
  size = {{ {width}, {height} }},
  center = true
}})'''
    )
    hypr_eval('hl.dispatch(hl.dsp.focus({workspace="3"}))')


def wait_for_diagnostic(log_path: Path, width: int, height: int) -> str:
    deadline = time.monotonic() + 25
    while time.monotonic() < deadline:
        lines = log_path.read_text(errors="replace").splitlines()
        reports = [line for line in lines if line.startswith("[gpui-frame-pacing]")]
        if reports:
            if len(reports) != 1 or f"window_logical_px={width}x{height}" not in reports[0]:
                raise RuntimeError(f"unexpected frame diagnostic: {reports}")
            return reports[0]
        time.sleep(0.05)
    raise RuntimeError(f"timed out waiting for frame diagnostic in {log_path}")


def capture_variant(variant: str, binary: Path, output: Path, source_sha: str) -> None:
    binary_sha = sha256(binary)
    try:
        initial_atspi_enabled = atspi_enabled()
    except RuntimeError as error:
        raise RuntimeError(f"AT-SPI session bus is unavailable: {error}") from error
    atspi = atspi_api()
    if output.exists() and any(output.iterdir()):
        raise RuntimeError(f"preserving existing evidence in {output}")
    output.mkdir(parents=True, exist_ok=True)
    initial = snapshot_desktop()
    initial["atspi_enabled"] = initial_atspi_enabled
    if any(client.get("class") == APP_CLASS for client in initial["clients"]):
        raise RuntimeError("close the existing Workbench before variant capture")
    (output / "desktop-before.json").write_text(json.dumps(initial, indent=2) + "\n")
    try:
        set_atspi_enabled(True)
        for width, height, requested_role, offset in (
            (1000, 700, "Outbound wire", (74, 456)),
            (1256, 756, "Outbound wire", (88, 468)),
        ):
            label = f"{width}x{height}"
            set_size_rule(width, height)
            env = os.environ.copy()
            env.pop("DISPLAY", None)
            env.update(
                {
                    "XDG_SESSION_TYPE": "wayland",
                    "WAYLAND_DISPLAY": os.environ.get("WAYLAND_DISPLAY", "wayland-1"),
                    "ELECTROCAD_FRAME_PACING_DIAGNOSTICS": "1",
                    "ELECTROCAD_FRAME_PACING_WINDOW_SIZE": f"{width}x{height}",
                    "ELECTROCAD_METRIC_CONSTRUCTION_DIAGNOSTICS": "1",
                }
            )
            log_path = output / f"{label}.log"
            with log_path.open("wb") as log_file:
                process = subprocess.Popen(
                    [str(binary)], cwd=ROOT, env=env, stdout=log_file, stderr=subprocess.STDOUT
                )
                try:
                    deadline = time.monotonic() + 30
                    client = None
                    while time.monotonic() < deadline:
                        client = app_client(process.pid)
                        if client is not None:
                            break
                        if process.poll() is not None:
                            raise RuntimeError(f"Workbench exited early: {log_path}")
                        time.sleep(0.1)
                    if client is None:
                        raise RuntimeError(f"Workbench did not map: {label}")
                    if client.get("size") != [width, height] or client.get("xwayland") is not False:
                        raise RuntimeError(f"wrong client size/backend: {client}")
                    if client.get("workspace", {}).get("name") != "3":
                        raise RuntimeError(f"Workbench is not on workspace 3: {client}")
                    time.sleep(0.8)
                    client_path = output / f"{label}-client.json"
                    client_path.write_text(json.dumps(client, indent=2) + "\n")
                    x, y = client["at"]
                    run(
                        [
                            "grim",
                            "-g",
                            f"{x},{y} {width}x{height}",
                            str(output / f"{label}-idle.png"),
                        ]
                    )
                    frame_report = wait_for_diagnostic(log_path, width, height)
                    px, py = x + offset[0], y + offset[1]
                    address = client["address"]
                    hypr_eval(f"hl.dispatch(hl.dsp.cursor.move({{x={px},y={py}}}))")
                    hypr_eval(
                        "hl.dispatch(hl.dsp.send_key_state({"
                        f"window=\"address:{address}\",key=\"mouse:272\","
                        "state=\"down\",mods=\"\"}))"
                    )
                    hypr_eval(
                        "hl.dispatch(hl.dsp.send_key_state({"
                        f"window=\"address:{address}\",key=\"mouse:272\","
                        "state=\"up\",mods=\"\"}))"
                    )
                    time.sleep(0.6)
                    selected_client = app_client(process.pid)
                    if selected_client is None or selected_client.get("size") != [width, height]:
                        raise RuntimeError("Workbench disappeared or resized during selection")
                    selection = verify_live_selection(process.pid, requested_role, atspi)
                    (output / f"{label}-selected-client.json").write_text(
                        json.dumps(selected_client, indent=2) + "\n"
                    )
                    observed_role = selection["observed_role"]
                    run(
                        [
                            "grim",
                            "-g",
                            f"{x},{y} {width}x{height}",
                            str(output / f"{label}-{observed_role.lower().replace(' ', '-')}.png"),
                        ]
                    )
                    meta = {
                        "variant": variant,
                        "source_sha256": source_sha,
                        "binary_sha256": binary_sha,
                        "native_wayland": True,
                        "xwayland": False,
                        "window_logical_px": [width, height],
                        "workspace": "3",
                        **selection,
                        "selection_input": "Hyprland-injected pointer move and button down/up",
                        "selection_input_offset_from_client": list(offset),
                        "selection_state_verified_before_screenshot": True,
                        "client_origin": [x, y],
                        "client_address": address,
                        "frame_diagnostic": frame_report,
                        "project_edit_or_save": False,
                        "simulation_started": False,
                    }
                    (output / f"{label}.json").write_text(json.dumps(meta, indent=2) + "\n")
                finally:
                    if process.poll() is None:
                        process.terminate()
                        try:
                            process.wait(timeout=5)
                        except subprocess.TimeoutExpired:
                            process.kill()
                            process.wait(timeout=5)
                    time.sleep(0.3)
    finally:
        cleanup_errors = []
        try:
            cleanup_errors.extend(restore_desktop(initial))
        except Exception as error:
            cleanup_errors.append(f"restore_desktop: {error}")
        finally:
            try:
                set_atspi_enabled(initial_atspi_enabled)
            except Exception as error:
                cleanup_errors.append(f"restore_atspi: {error}")

        final = None
        try:
            final = snapshot_desktop()
            final["atspi_enabled"] = atspi_enabled()
        except Exception as error:
            cleanup_errors.append(f"snapshot_desktop_after: {error}")

        after_path = output / "desktop-after.json"
        if final is None:
            after_record = {
                "snapshot_error": "unable to obtain final Hyprland/AT-SPI state",
                "atspi_enabled_expected": initial_atspi_enabled,
                "restoration_errors": cleanup_errors,
            }
        else:
            after_record = final
        try:
            after_path.write_text(json.dumps(after_record, indent=2) + "\n")
        except Exception as error:
            cleanup_errors.append(f"write_desktop_after: {error}")

        if final is not None:
            try:
                verify_desktop_restored(initial, final)
            except Exception as error:
                cleanup_errors.append(f"verify_desktop_after: {error}")
        if cleanup_errors:
            after_record["restoration_errors"] = cleanup_errors
            try:
                after_path.write_text(json.dumps(after_record, indent=2) + "\n")
            except Exception:
                pass
            raise RuntimeError("desktop restoration incomplete: " + "; ".join(cleanup_errors))


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--variant", choices=("vec", "array"), required=True)
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--source-sha256", required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    if not args.binary.is_file():
        parser.error(f"binary does not exist or is not a file: {args.binary}")
    capture_variant(
        args.variant, args.binary.resolve(), args.output.resolve(), args.source_sha256
    )


if __name__ == "__main__":
    main()
