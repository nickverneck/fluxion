#!/usr/bin/env python3
"""Native Wayland test of direct AT-SPI Focus on a wire property."""
from __future__ import annotations

import hashlib
import json
import os
import subprocess
import time
from pathlib import Path

import gi
from PIL import Image

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi

ROOT = Path(__file__).resolve().parent
REPO = Path("/home/nick/dev/fluxion")
CLASS = "com.electrocad.workbench"
ACCENT = (0x62, 0xD6, 0xD0)
Atspi.init()


def run(args, check=True):
    result = subprocess.run(args, check=False, capture_output=True, text=True)
    if check and result.returncode:
        raise RuntimeError(f"{args} failed: {result.stdout}\n{result.stderr}")
    return result.stdout.strip()


def jcmd(args):
    return json.loads(run(args))


def atspi_status():
    value = run([
        "gdbus", "call", "--session", "--dest", "org.a11y.Bus",
        "--object-path", "/org/a11y/bus", "--method",
        "org.freedesktop.DBus.Properties.Get", "org.a11y.Status", "IsEnabled",
    ]).lower()
    if "<true>" in value:
        return True
    if "<false>" in value:
        return False
    raise RuntimeError(f"unrecognized AT-SPI state: {value}")


def set_atspi(enabled):
    run([
        "gdbus", "call", "--session", "--dest", "org.a11y.Bus",
        "--object-path", "/org/a11y/bus", "--method",
        "org.freedesktop.DBus.Properties.Set", "org.a11y.Status", "IsEnabled",
        f"<{str(enabled).lower()}>",
    ])


def hypr(code):
    output = run(["hyprctl", "eval", code])
    if output != "ok":
        raise RuntimeError(output)


def clients():
    return jcmd(["hyprctl", "clients", "-j"])


def client_for_pid(pid):
    return next((c for c in clients() if c.get("class") == CLASS and c.get("pid") == pid), None)


def walk(node):
    yield node
    for i in range(node.get_child_count()):
        child = node.get_child_at_index(i)
        if child is not None:
            yield from walk(child)


def nodes(pid):
    desktop = Atspi.get_desktop(0)
    app = None
    for i in range(desktop.get_child_count()):
        candidate = desktop.get_child_at_index(i)
        if candidate is not None:
            try:
                if candidate.get_process_id() == pid:
                    app = candidate
                    break
            except Exception:
                pass
    if app is None:
        raise RuntimeError(f"AT-SPI app missing for pid {pid}")
    return list(walk(app))


def name(node):
    try:
        return node.get_name() or ""
    except Exception:
        return ""


def has_state(node, value):
    return node.get_state_set().contains(getattr(Atspi.StateType, value))


def extents(node):
    try:
        box = Atspi.Component.get_extents(node, Atspi.CoordType.SCREEN)
        return [box.x, box.y, box.width, box.height]
    except Exception:
        return None


def row(node):
    return {
        "name": name(node),
        "role": node.get_role_name(),
        "focused": has_state(node, "FOCUSED"),
        "selected": has_state(node, "SELECTED"),
        "showing": has_state(node, "SHOWING"),
        "focusable": has_state(node, "FOCUSABLE"),
        "enabled": has_state(node, "ENABLED"),
        "extents": extents(node),
    }


def named(pid, target):
    found = [n for n in nodes(pid) if name(n) == target]
    if not found:
        raise RuntimeError(f"missing AT-SPI node: {target!r}")
    return found[0]


def stable_identity_rows(pid):
    """Accessibility identity projection; ignore geometry, focus, and scroll cues."""
    excluded_scroll_cues = ("More properties ", "Scroll Properties ")
    result = []
    for node in nodes(pid):
        accessible_name = name(node)
        if not accessible_name or accessible_name.startswith(excluded_scroll_cues):
            continue
        result.append({
            "name": accessible_name,
            "role": node.get_role_name(),
            "selected": has_state(node, "SELECTED"),
        })
    return result


def stable_selection(rows):
    """Project selected items without transient focus or layout properties."""
    return [{"name": item["name"], "role": item["role"], "selected": item["selected"]} for item in rows]


def save_tree(pid, client, label):
    data = {
        "label": label,
        "client_size": client["size"],
        "nodes": [row(n) for n in nodes(pid) if name(n)],
    }
    (ROOT / f"{label}.json").write_text(json.dumps(data, indent=2, ensure_ascii=False) + "\n")
    return data


def capture(client, label):
    x, y = client["at"]
    width, height = client["size"]
    path = ROOT / f"{label}.png"
    run(["grim", "-g", f"{x},{y} {width}x{height}", str(path)])
    image = Image.open(path)
    if image.size != (width, height):
        raise RuntimeError(f"{label} screenshot size {image.size} != window {(width, height)}")
    return image.convert("RGB")


def pixel_near_accent(pixel):
    return all(abs(int(pixel[i]) - ACCENT[i]) <= 8 for i in range(3))


def ring_pixel_count(image, bounds):
    x, y, width, height = bounds
    image_width, image_height = image.size
    # Test a narrow strip around the outer bounds, where the 2 px focus border is painted.
    count = 0
    matched = []
    for py in range(max(0, y - 3), min(image_height, y + height + 3)):
        for px in range(max(0, x - 3), min(image_width, x + width + 3)):
            near_edge = (
                px < x + 3 or px >= x + width - 3
                or py < y + 3 or py >= y + height - 3
            )
            if near_edge and pixel_near_accent(image.getpixel((px, py))):
                count += 1
                matched.append([px, py])
    return {"pixels_within_8_rgb": count, "sample_coordinates": matched[:24], "accent_rgb": list(ACCENT)}


def panel_bounds(width, height):
    # Measured from the native frame captures: right Properties panel begins at
    # x=784/964, below the 55 px title/toolbar, and ends above simulation bar.
    left = width - (216 if width == 1000 else 292)
    bottom = 480 if width == 1000 else 533
    return [left, 55, width, bottom]


def within(inner, outer):
    x, y, w, h = inner
    left, top, right, bottom = outer
    return x >= left and y >= top and x + w <= right and y + h <= bottom


def click_action(node):
    if node.get_n_actions() == 0 or not node.do_action(0):
        raise RuntimeError(f"AT-SPI action failed: {name(node)}")
    time.sleep(0.25)


def scroll_bottom(pid):
    count = 0
    for _ in range(20):
        button = next((n for n in nodes(pid) if name(n).startswith("Scroll Properties downward") and has_state(n, "ENABLED")), None)
        if button is None:
            break
        click_action(button)
        count += 1
    time.sleep(0.35)
    return count


def resize(client, width, height):
    selector = "address:" + client["address"]
    hypr(f'hl.dispatch(hl.dsp.window.resize({{window={json.dumps(selector)},x={width},y={height},relative=false}}))')
    deadline = time.monotonic() + 10
    while time.monotonic() < deadline:
        current = client_for_pid(client["pid"])
        if current and current["size"] == [width, height]:
            return current
        time.sleep(0.1)
    raise RuntimeError(f"resize did not reach {width}x{height}")


def direct_focus_check(pid, client, label):
    heading = named(pid, "Properties for Return wire")
    field = named(pid, "Return wire initial temperature in °C")
    before = {"field": row(field), "heading": row(heading)}
    returned = bool(field.grab_focus())
    time.sleep(0.9)
    heading = named(pid, "Properties for Return wire")
    field = named(pid, "Return wire initial temperature in °C")
    after = {"field": row(field), "heading": row(heading)}
    bounds = after["field"]["extents"]
    panel = panel_bounds(client["size"][0], client["size"][1])
    image = capture(client, label)
    ring = ring_pixel_count(image, bounds) if bounds and bounds[0] >= 0 and bounds[1] >= 0 else {"pixels_within_8_rgb": 0, "sample_coordinates": [], "accent_rgb": list(ACCENT)}
    visible = bool(bounds and within(bounds, panel))
    data = {
        "grab_focus_returned": returned,
        "before": before,
        "after": after,
        "client_size": client["size"],
        "properties_panel_bounds_window_local": panel,
        "field_bounds_inside_properties_panel": visible,
        "focus_ring_pixels_near_accent": ring,
        "screenshot": f"{label}.png",
        "screenshot_dimensions": image.size,
    }
    (ROOT / f"{label}-check.json").write_text(json.dumps(data, indent=2) + "\n")
    save_tree(pid, client, label)
    if not returned or not after["field"]["focused"] or not after["field"]["showing"] or not visible or ring["pixels_within_8_rgb"] < 16:
        raise RuntimeError(f"direct native focus failed visibility or ring acceptance: {json.dumps(data)}")
    return data


def setting(schema, key):
    return run(["gsettings", "get", schema, key])


def stable_client_set(values):
    fields = ("address", "class", "title", "at", "size", "workspace", "floating", "xwayland")
    result = []
    for client in values:
        item = {key: client.get(key) for key in fields}
        if isinstance(item["workspace"], dict):
            item["workspace"] = item["workspace"].get("name")
        result.append(item)
    return sorted(result, key=lambda x: (str(x["class"]), str(x["title"]), str(x["address"])))


before = {
    "workspace": jcmd(["hyprctl", "activeworkspace", "-j"]),
    "active_window": jcmd(["hyprctl", "activewindow", "-j"]),
    "cursor": jcmd(["hyprctl", "cursorpos", "-j"]),
    "clients": clients(),
    "workspaces": jcmd(["hyprctl", "workspaces", "-j"]),
    "monitors": jcmd(["hyprctl", "monitors", "-j"]),
    "atspi_enabled": atspi_status(),
    "toolkit_accessibility": setting("org.gnome.desktop.interface", "toolkit-accessibility"),
    "screen_reader_enabled": setting("org.gnome.desktop.a11y.applications", "screen-reader-enabled"),
    "source_sha256": run(["sha256sum", str(REPO / "prototypes/workbench-ui/src/main.rs")]).split()[0],
    "binary_sha256": run(["sha256sum", str(REPO / "prototypes/workbench-ui/target/debug/electrocad-workbench-prototype")]).split()[0],
    "hyprland_version": run(["hyprctl", "version"]),
}
(ROOT / "desktop-before.json").write_text(json.dumps(before, indent=2) + "\n")
if any(c.get("class") == CLASS for c in before["clients"]):
    raise SystemExit("Workbench already present; aborting")

process = None
log = None
errors = []
results = {}
try:
    set_atspi(True)
    hypr(f'''if FocusActionRetestRule then FocusActionRetestRule:set_enabled(false) end
FocusActionRetestRule = hl.window_rule({{name="electrocad-focus-action-retest",match={{class="{CLASS}"}},float=true,size={{1000,700}},center=true}})''')
    env = os.environ.copy()
    env.pop("DISPLAY", None)
    env["XDG_SESSION_TYPE"] = "wayland"
    env.setdefault("WAYLAND_DISPLAY", "wayland-1")
    binary = REPO / "prototypes/workbench-ui/target/debug/electrocad-workbench-prototype"
    log = (ROOT / "workbench.log").open("wb")
    process = subprocess.Popen([str(binary)], cwd=REPO, env=env, stdout=log, stderr=subprocess.STDOUT)
    deadline = time.monotonic() + 30
    client = None
    while time.monotonic() < deadline:
        client = client_for_pid(process.pid)
        if client:
            break
        if process.poll() is not None:
            raise RuntimeError(f"Workbench exited {process.returncode}")
        time.sleep(0.1)
    if not client or client["size"] != [1000, 700] or client["xwayland"] is not False:
        raise RuntimeError(f"unexpected native Workbench client: {client}")
    pid = process.pid
    time.sleep(0.6)
    save_tree(pid, client, "initial-1000x700")
    capture(client, "initial-1000x700")
    click_action(named(pid, "Return wire: Cu · AWG 12 · 2.00 m"))
    selected = [row(n) for n in nodes(pid) if row(n)["role"] == "tree item" and row(n)["selected"]]
    headings = [name(n) for n in nodes(pid) if name(n).startswith("Properties for ")]
    if len(selected) != 1 or not selected[0]["name"].startswith("Return wire:") or "Properties for Return wire" not in headings:
        raise RuntimeError(f"Return selection/inspector mismatch: {selected=} {headings=}")
    results["selected_return_state"] = {"tree_items": selected, "inspector_headings": headings}

    compact_scrolls = scroll_bottom(pid)
    compact = client_for_pid(pid)
    save_tree(pid, compact, "compact-properties-bottom-1000x700")
    capture(compact, "compact-properties-bottom-1000x700")
    pre = row(named(pid, "Return wire initial temperature in °C"))
    if pre["extents"] is None or pre["extents"][1] + pre["extents"][3] > 55:
        raise RuntimeError(f"compact target was not offscreen before focus: {pre}")
    results["compact_scroll_actions"] = compact_scrolls
    results["compact_before_focus"] = pre
    results["compact_identity_before_focus"] = stable_identity_rows(pid)
    results["compact_direct_focus"] = direct_focus_check(pid, compact, "direct-focus-revealed-1000x700")
    results["compact_identity_after_focus"] = stable_identity_rows(pid)
    results["compact_identity_unchanged"] = results["compact_identity_before_focus"] == results["compact_identity_after_focus"]

    resized = resize(client_for_pid(pid), 1256, 756)
    time.sleep(0.5)
    retained = row(named(pid, "Return wire initial temperature in °C"))
    retained_image = capture(resized, "resize-held-focus-1256x756")
    retained_panel = panel_bounds(1256, 756)
    retained_ring = ring_pixel_count(retained_image, retained["extents"]) if retained["extents"] and retained["extents"][1] >= 0 else {"pixels_within_8_rgb": 0}
    results["resize_held_focus"] = {
        "field": retained,
        "panel_bounds_window_local": retained_panel,
        "field_bounds_inside_properties_panel": bool(retained["extents"] and within(retained["extents"], retained_panel)),
        "focus_ring_pixels_near_accent": retained_ring,
        "screenshot": "resize-held-focus-1256x756.png",
    }
    save_tree(pid, resized, "resize-held-focus-1256x756")
    if not retained["focused"] or not results["resize_held_focus"]["field_bounds_inside_properties_panel"] or retained_ring.get("pixels_within_8_rgb", 0) < 16:
        raise RuntimeError(f"focus/reveal did not survive resize: {results['resize_held_focus']}")

    copper = named(pid, "Copper selected for Return wire")
    if not copper.grab_focus():
        raise RuntimeError("could not move focus to Return wire Copper radio")
    time.sleep(0.25)
    wide_scrolls = scroll_bottom(pid)
    wide = client_for_pid(pid)
    save_tree(pid, wide, "wide-properties-bottom-1256x756")
    capture(wide, "wide-properties-bottom-1256x756")
    prewide = row(named(pid, "Return wire initial temperature in °C"))
    if prewide["extents"] is None or (prewide["extents"][1] >= 55 and prewide["extents"][1] + prewide["extents"][3] <= 533):
        raise RuntimeError(f"wide target was not offscreen before second direct focus: {prewide}")
    results["wide_scroll_actions"] = wide_scrolls
    results["wide_before_focus"] = prewide
    results["wide_identity_before_focus"] = stable_identity_rows(pid)
    results["wide_direct_focus"] = direct_focus_check(pid, wide, "direct-focus-revealed-1256x756")
    results["wide_identity_after_focus"] = stable_identity_rows(pid)
    results["wide_identity_unchanged"] = results["wide_identity_before_focus"] == results["wide_identity_after_focus"]

    selection_after = [row(n) for n in nodes(pid) if row(n)["role"] == "tree item" and row(n)["selected"]]
    headings_after = [name(n) for n in nodes(pid) if name(n).startswith("Properties for ")]
    results["selection_unchanged"] = stable_selection(selection_after) == stable_selection(selected) and headings_after == headings
    results["labels_fingerprint"] = hashlib.sha256(json.dumps(
        results["wide_identity_after_focus"], ensure_ascii=False, sort_keys=True, separators=(",", ":"),
    ).encode()).hexdigest()
    results["project_edit_or_save"] = False
    results["simulation_started"] = False
    results["selection_after"] = {"tree_items": selection_after, "inspector_headings": headings_after}
    (ROOT / "interaction-summary.json").write_text(json.dumps(results, indent=2, ensure_ascii=False) + "\n")
    if not results["selection_unchanged"] or not results["compact_identity_unchanged"] or not results["wide_identity_unchanged"]:
        raise RuntimeError("stable design/run labels or selection changed during focus check")
finally:
    if process is not None and process.poll() is None:
        process.terminate()
        try:
            process.wait(timeout=5)
        except subprocess.TimeoutExpired:
            process.kill()
            process.wait(timeout=5)
    if log is not None:
        log.close()
    try:
        hypr("if FocusActionRetestRule then FocusActionRetestRule:set_enabled(false) end")
    except Exception as e:
        errors.append(f"disable temporary window rule: {e}")
    try:
        workspace_name = before["workspace"].get("name", "1")
        hypr(f"hl.dispatch(hl.dsp.focus({{workspace={json.dumps(str(workspace_name))}}}))")
    except Exception as e:
        errors.append(f"restore workspace: {e}")
    address = before["active_window"].get("address")
    if address and address != "0x0":
        try:
            hypr(f"hl.dispatch(hl.dsp.focus({{window={json.dumps('address:' + address)}}}))")
        except Exception as e:
            errors.append(f"restore active window: {e}")
    try:
        cursor = before["cursor"]
        hypr(f"hl.dispatch(hl.dsp.cursor.move({{x={cursor['x']},y={cursor['y']}}}))")
    except Exception as e:
        errors.append(f"restore cursor: {e}")
    try:
        set_atspi(before["atspi_enabled"])
    except Exception as e:
        errors.append(f"restore AT-SPI flag: {e}")

    time.sleep(0.2)
    after = {
        "workspace": jcmd(["hyprctl", "activeworkspace", "-j"]),
        "active_window": jcmd(["hyprctl", "activewindow", "-j"]),
        "cursor": jcmd(["hyprctl", "cursorpos", "-j"]),
        "clients": clients(),
        "workspaces": jcmd(["hyprctl", "workspaces", "-j"]),
        "monitors": jcmd(["hyprctl", "monitors", "-j"]),
        "atspi_enabled": atspi_status(),
        "toolkit_accessibility": setting("org.gnome.desktop.interface", "toolkit-accessibility"),
        "screen_reader_enabled": setting("org.gnome.desktop.a11y.applications", "screen-reader-enabled"),
    }
    busctl = run(["busctl", "--user", "get-property", "org.a11y.Bus", "/org/a11y/bus", "org.a11y.Status", "IsEnabled"], check=False)
    (ROOT / "desktop-after.json").write_text(json.dumps(after, indent=2) + "\n")
    (ROOT / "external-accessibility-after.txt").write_text(busctl + "\n")
    geometry_keys = ("id", "name", "description", "make", "model", "serial", "width", "height", "physicalWidth", "physicalHeight", "x", "y", "scale", "transform", "disabled")
    monitor_before = [[m.get(k) for k in geometry_keys] for m in before["monitors"]]
    monitor_after = [[m.get(k) for k in geometry_keys] for m in after["monitors"]]
    workspace_before = sorted((w.get("id"), w.get("name"), w.get("monitor"), w.get("windows")) for w in before["workspaces"])
    workspace_after = sorted((w.get("id"), w.get("name"), w.get("monitor"), w.get("windows")) for w in after["workspaces"])
    restoration = {
        "active_workspace": after["workspace"].get("name") == before["workspace"].get("name"),
        "active_window": after["active_window"].get("address") == before["active_window"].get("address"),
        "cursor": after["cursor"] == before["cursor"],
        "client_set_and_geometry": stable_client_set(after["clients"]) == stable_client_set(before["clients"]),
        "workspace_set": workspace_after == workspace_before,
        "monitor_layout": monitor_after == monitor_before,
        "atspi_exact": after["atspi_enabled"] == before["atspi_enabled"],
        "external_atspi_disabled_after_exit": "b false" in busctl.lower() if not before["atspi_enabled"] else "b true" in busctl.lower(),
        "toolkit_accessibility": after["toolkit_accessibility"] == before["toolkit_accessibility"],
        "screen_reader_enabled": after["screen_reader_enabled"] == before["screen_reader_enabled"],
        "workbench_closed": all(c.get("class") != CLASS for c in after["clients"]),
        "cleanup_errors": errors,
    }
    (ROOT / "restoration-check.json").write_text(json.dumps(restoration, indent=2) + "\n")
    if any(v is False for k, v in restoration.items() if k != "cleanup_errors") or errors:
        raise RuntimeError(f"desktop restoration check failed: {restoration}")
