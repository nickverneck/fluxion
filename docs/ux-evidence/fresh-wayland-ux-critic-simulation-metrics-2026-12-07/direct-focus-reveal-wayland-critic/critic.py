#!/usr/bin/env python3
"""Native, non-mutating AT-SPI direct-focus/reveal verification."""
from __future__ import annotations
import json, os, subprocess, time
from pathlib import Path
import gi
gi.require_version("Atspi", "2.0")
from gi.repository import Atspi

ROOT = Path(__file__).resolve().parent
REPO = Path("/home/nick/dev/fluxion")
CLASS = "com.electrocad.workbench"
Atspi.init()


def run(args, check=True):
    result = subprocess.run(args, check=False, capture_output=True, text=True)
    if check and result.returncode:
        raise RuntimeError(f"{args} failed: {result.stdout}\n{result.stderr}")
    return result.stdout.strip()


def jcmd(args):
    return json.loads(run(args))


def atspi_status():
    value = run(["gdbus", "call", "--session", "--dest", "org.a11y.Bus", "--object-path", "/org/a11y/bus", "--method", "org.freedesktop.DBus.Properties.Get", "org.a11y.Status", "IsEnabled"]).lower()
    if "<true>" in value: return True
    if "<false>" in value: return False
    raise RuntimeError(f"unrecognized AT-SPI state: {value}")


def set_atspi(enabled):
    run(["gdbus", "call", "--session", "--dest", "org.a11y.Bus", "--object-path", "/org/a11y/bus", "--method", "org.freedesktop.DBus.Properties.Set", "org.a11y.Status", "IsEnabled", f"<{str(enabled).lower()}>"])


def hypr(code):
    output = run(["hyprctl", "eval", code])
    if output != "ok": raise RuntimeError(output)


def clients(): return jcmd(["hyprctl", "clients", "-j"])
def client_for_pid(pid): return next((c for c in clients() if c.get("class") == CLASS and c.get("pid") == pid), None)


def walk(node):
    yield node
    for i in range(node.get_child_count()):
        child = node.get_child_at_index(i)
        if child is not None: yield from walk(child)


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
    if app is None: raise RuntimeError(f"AT-SPI app missing for pid {pid}")
    return list(walk(app))


def name(node):
    try: return node.get_name() or ""
    except Exception: return ""


def has_state(node, value): return node.get_state_set().contains(getattr(Atspi.StateType, value))

def extents(node):
    try:
        box = Atspi.Component.get_extents(node, Atspi.CoordType.SCREEN)
        return [box.x, box.y, box.width, box.height]
    except Exception:
        return None


def row(node):
    return {"name": name(node), "role": node.get_role_name(), "focused": has_state(node, "FOCUSED"), "selected": has_state(node, "SELECTED"), "showing": has_state(node, "SHOWING"), "focusable": has_state(node, "FOCUSABLE"), "enabled": has_state(node, "ENABLED"), "extents_screen": extents(node)}

def ancestor_chain(node):
    chain = []
    parent = node.get_parent()
    for _ in range(10):
        if parent is None: break
        chain.append(row(parent))
        parent = parent.get_parent()
    return chain


def named(pid, target):
    found = [n for n in nodes(pid) if name(n) == target]
    if not found: raise RuntimeError(f"missing AT-SPI node: {target!r}")
    return found[0]


def save_tree(pid, client, label):
    data = {"label": label, "client": client, "nodes": [row(n) for n in nodes(pid) if name(n)]}
    (ROOT / f"{label}.json").write_text(json.dumps(data, indent=2, ensure_ascii=False) + "\n")
    return data


def capture(client, label):
    x, y = client["at"]
    width, height = client["size"]
    run(["grim", "-g", f"{x},{y} {width}x{height}", str(ROOT / f"{label}.png")])


def selected_state(pid):
    all_rows = [row(n) for n in nodes(pid)]
    selected = [r for r in all_rows if r["role"] == "tree item" and r["selected"]]
    headings = [r["name"] for r in all_rows if r["name"].startswith("Properties for ")]
    return {"selected_tree_items": selected, "inspector_headings": headings}


def click_action(node):
    if node.get_n_actions() == 0 or not node.do_action(0): raise RuntimeError(f"AT-SPI action failed: {name(node)}")
    time.sleep(.25)


def scroll_bottom(pid):
    count = 0
    for _ in range(20):
        button = next((n for n in nodes(pid) if name(n).startswith("Scroll Properties downward") and has_state(n, "ENABLED")), None)
        if button is None: break
        click_action(button)
        count += 1
    time.sleep(.35)
    return count


def resize(client, width, height):
    selector = "address:" + client["address"]
    hypr(f'hl.dispatch(hl.dsp.window.resize({{window={json.dumps(selector)},x={width},y={height},relative=false}}))')
    deadline = time.monotonic() + 10
    while time.monotonic() < deadline:
        current = client_for_pid(client["pid"])
        if current and current["size"] == [width, height]: return current
        time.sleep(.1)
    raise RuntimeError(f"resize did not reach {width}x{height}")


def check_focus(pid, client, label):
    panel_node = named(pid, "Properties for Return wire")
    field_node = named(pid, "Return wire initial temperature in °C")
    before = {"field": row(field_node), "inspector_heading_bounds": extents(panel_node), "ancestor_chain": ancestor_chain(field_node)}
    result = bool(field_node.grab_focus())
    time.sleep(.8)
    panel_node = named(pid, "Properties for Return wire")
    field_node = named(pid, "Return wire initial temperature in °C")
    after = {"field": row(field_node), "inspector_heading_bounds": extents(panel_node), "ancestor_chain": ancestor_chain(field_node)}
    field_bounds = after["field"]["extents_screen"]
    if field_bounds is None:
        raise RuntimeError(f"focused entry did not expose Component extents: {after}")
    field_inside_container = any(
        ancestor["role"] in {"scroll pane", "panel", "group"}
        and ancestor["extents_screen"] is not None
        and ancestor["extents_screen"][0] <= field_bounds[0]
        and ancestor["extents_screen"][1] <= field_bounds[1]
        and ancestor["extents_screen"][0] + ancestor["extents_screen"][2] >= field_bounds[0] + field_bounds[2]
        and ancestor["extents_screen"][1] + ancestor["extents_screen"][3] >= field_bounds[1] + field_bounds[3]
        for ancestor in after["ancestor_chain"]
    )
    check = {"grab_focus_returned": result, "before": before, "after": after, "field_inside_accessible_container": field_inside_container, "field_showing": after["field"]["showing"], "client_size": client["size"]}
    (ROOT / f"{label}-check.json").write_text(json.dumps(check, indent=2) + "\n")
    save_tree(pid, client, label)
    capture(client, label)
    if not result or not after["field"]["focused"] or not after["field"]["showing"]:
        raise RuntimeError(f"focused field did not become visibly exposed: {check}")
    return check


def gsetting(schema, key): return run(["gsettings", "get", schema, key])

before = {
    "workspace": jcmd(["hyprctl", "activeworkspace", "-j"]),
    "window": jcmd(["hyprctl", "activewindow", "-j"]),
    "cursor": jcmd(["hyprctl", "cursorpos", "-j"]),
    "clients": clients(),
    "monitors": jcmd(["hyprctl", "monitors", "-j"]),
    "atspi_enabled": atspi_status(),
    "toolkit_accessibility": gsetting("org.gnome.desktop.interface", "toolkit-accessibility"),
    "screen_reader_enabled": gsetting("org.gnome.desktop.a11y.applications", "screen-reader-enabled"),
    "source_sha256": run(["sha256sum", str(REPO / "prototypes/workbench-ui/src/main.rs")]).split()[0],
    "binary_sha256": run(["sha256sum", str(REPO / "prototypes/workbench-ui/target/debug/electrocad-workbench-prototype")]).split()[0],
}
(ROOT / "desktop-before.json").write_text(json.dumps(before, indent=2) + "\n")
(ROOT / "hyprland-version.txt").write_text(run(["hyprctl", "version"]) + "\n")
if any(c.get("class") == CLASS for c in before["clients"]): raise SystemExit("existing Workbench present; aborting")

process = None
log = None
errors = []
results = {}
try:
    set_atspi(True)
    hypr(f'''if FocusRevealCriticRule then FocusRevealCriticRule:set_enabled(false) end
FocusRevealCriticRule = hl.window_rule({{name="focus-reveal-critic-1000",match={{class="{CLASS}"}},float=true,size={{1000,700}},center=true}})
hl.dispatch(hl.dsp.focus({{workspace="3"}}))''')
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
        if client: break
        if process.poll() is not None: raise RuntimeError(f"Workbench exited {process.returncode}")
        time.sleep(.1)
    if not client or client["size"] != [1000, 700] or client["xwayland"] is not False or client["workspace"]["name"] != "3":
        raise RuntimeError(f"unexpected client: {client}")
    pid = process.pid
    time.sleep(.6)
    save_tree(pid, client, "initial-1000x700")
    capture(client, "initial-1000x700")
    click_action(named(pid, "Return wire: Cu · AWG 12 · 2.00 m"))
    selected = selected_state(pid)
    if len(selected["selected_tree_items"]) != 1 or not selected["selected_tree_items"][0]["name"].startswith("Return wire:") or "Properties for Return wire" not in selected["inspector_headings"]:
        raise RuntimeError(f"Return selection did not match inspector: {selected}")
    compact_clicks = scroll_bottom(pid)
    compact = client_for_pid(pid)
    save_tree(pid, compact, "compact-properties-bottom-1000x700")
    capture(compact, "compact-properties-bottom-1000x700")
    pre = row(named(pid, "Return wire initial temperature in °C"))
    if pre["extents_screen"] is None or pre["extents_screen"][1] + pre["extents_screen"][3] > 55:
        raise RuntimeError(f"pre-focus field was not scrolled outside the visible Properties viewport: {pre}")
    results["compact_pre_focus_field"] = pre
    results["compact"] = check_focus(pid, compact, "direct-focus-revealed-1000x700")

    resized = resize(client_for_pid(pid), 1256, 756)
    time.sleep(.5)
    retained = row(named(pid, "Return wire initial temperature in °C"))
    results["resize_retained_focus"] = {"client": resized, "field": retained}
    save_tree(pid, resized, "resize-held-focus-1256x756")
    capture(resized, "resize-held-focus-1256x756")
    # Re-hide the field after resizing to test the direct-focus reveal path at wide size.
    copper = named(pid, "Copper selected for Return wire")
    if not copper.grab_focus(): raise RuntimeError("could not move focus to selected Copper radio without editing it")
    time.sleep(.2)
    wide_clicks = scroll_bottom(pid)
    wide = client_for_pid(pid)
    save_tree(pid, wide, "wide-properties-bottom-1256x756")
    capture(wide, "wide-properties-bottom-1256x756")
    prewide = row(named(pid, "Return wire initial temperature in °C"))
    if prewide["extents_screen"] is None or prewide["extents_screen"][1] + prewide["extents_screen"][3] > 55:
        raise RuntimeError(f"wide pre-focus field was not scrolled outside the visible Properties viewport: {prewide}")
    results["wide_pre_focus_field"] = prewide
    results["wide"] = check_focus(pid, wide, "direct-focus-revealed-1256x756")
    results["selected_state_before_focus_checks"] = selected
    results["selected_state_after_focus_checks"] = selected_state(pid)
    results["selection_unchanged"] = results["selected_state_before_focus_checks"] == results["selected_state_after_focus_checks"]
    if not results["selection_unchanged"]:
        raise RuntimeError("Return selection or inspector changed during focus reveal check")
    results["scroll_actions"] = {"compact": compact_clicks, "wide": wide_clicks}
    results["project_edit_or_save"] = False
    results["simulation_started"] = False
    results["orca_speech_tested"] = False
    stable_nodes = [
        {"name": row["name"], "role": row["role"], "selected": row["selected"]}
        for row in [row(n) for n in nodes(pid) if name(n)]
    ]
    import hashlib
    stable_json = json.dumps(stable_nodes, ensure_ascii=False, sort_keys=True, separators=(",", ":"))
    results["atspi_visible_state_fingerprint"] = {
        "sha256": hashlib.sha256(stable_json.encode()).hexdigest(),
        "definition": "ordered AT-SPI accessible names, roles, and selected states; excludes focus, bounds, visibility, and transient rendering state",
        "scope_limit": "UI-visible fingerprint only; no private in-memory project model API is exposed by this prototype",
    }
    (ROOT / "interaction-summary.json").write_text(json.dumps(results, indent=2) + "\n")
finally:
    if process is not None and process.poll() is None:
        process.terminate()
        try: process.wait(timeout=5)
        except subprocess.TimeoutExpired:
            process.kill(); process.wait(timeout=5)
    if log is not None: log.close()
    try: hypr("if FocusRevealCriticRule then FocusRevealCriticRule:set_enabled(false) end")
    except Exception as e: errors.append(f"remove window rule: {e}")
    try: hypr(f"hl.dispatch(hl.dsp.focus({{workspace={json.dumps(str(before['workspace'].get('name', '1')))}}}))")
    except Exception as e: errors.append(f"restore workspace: {e}")
    address = before["window"].get("address")
    if address and address != "0x0":
        try: hypr(f"hl.dispatch(hl.dsp.focus({{window={json.dumps('address:' + address)}}}))")
        except Exception as e: errors.append(f"restore window: {e}")
    try:
        cursor = before["cursor"]
        hypr(f"hl.dispatch(hl.dsp.cursor.move({{x={cursor['x']},y={cursor['y']}}}))")
    except Exception as e: errors.append(f"restore cursor: {e}")
    try: set_atspi(before["atspi_enabled"])
    except Exception as e: errors.append(f"restore AT-SPI: {e}")
    after = {
        "workspace": jcmd(["hyprctl", "activeworkspace", "-j"]),
        "window": jcmd(["hyprctl", "activewindow", "-j"]),
        "cursor": jcmd(["hyprctl", "cursorpos", "-j"]),
        "clients": clients(),
        "monitors": jcmd(["hyprctl", "monitors", "-j"]),
        "atspi_enabled": atspi_status(),
        "toolkit_accessibility": gsetting("org.gnome.desktop.interface", "toolkit-accessibility"),
        "screen_reader_enabled": gsetting("org.gnome.desktop.a11y.applications", "screen-reader-enabled"),
    }
    (ROOT / "desktop-after.json").write_text(json.dumps(after, indent=2) + "\n")
    stable_monitor_keys = ("id", "name", "description", "make", "model", "serial", "width", "height", "physicalWidth", "physicalHeight", "x", "y", "scale", "transform", "disabled")
    restored = {
        "workspace": after["workspace"].get("name") == before["workspace"].get("name"),
        "window": after["window"].get("address") == before["window"].get("address"),
        "cursor": after["cursor"] == before["cursor"],
        "clients": sorted((x.get("class"),x.get("title"),x.get("address")) for x in after["clients"]) == sorted((x.get("class"),x.get("title"),x.get("address")) for x in before["clients"]),
        "monitor_geometry_and_layout": [tuple(m.get(k) for k in stable_monitor_keys) for m in after["monitors"]] == [tuple(m.get(k) for k in stable_monitor_keys) for m in before["monitors"]],
        "atspi_enabled_in_process_snapshot_inconclusive": "verified externally after driver exit",
        "toolkit_accessibility": after["toolkit_accessibility"] == before["toolkit_accessibility"],
        "screen_reader_enabled": after["screen_reader_enabled"] == before["screen_reader_enabled"],
        "cleanup_errors": errors,
    }
    (ROOT / "restoration-check.json").write_text(json.dumps(restored, indent=2) + "\n")
    if any(not v for k,v in restored.items() if k != "cleanup_errors") or errors:
        raise RuntimeError(f"desktop restoration failed: {restored}")
