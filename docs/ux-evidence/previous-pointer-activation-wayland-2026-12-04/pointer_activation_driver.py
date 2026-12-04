#!/usr/bin/python3
"""Injected-pointer focus and boundary check for Results Previous."""

import json
import subprocess
import sys
import time
from pathlib import Path

import gi

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi


ROOT = Path(__file__).resolve().parent
TARGET_PID = int(sys.argv[1])
WINDOW_RECT = None
WINDOW = None


def mono():
    return time.monotonic_ns()


def emit(action, **fields):
    row = {"action": action, "at_ns": mono(), **fields}
    print(json.dumps(row, ensure_ascii=False), flush=True)


def hypr_eval(code):
    result = subprocess.check_output(["hyprctl", "eval", code], text=True).strip()
    if result != "ok":
        raise RuntimeError(f"Hyprland evaluation failed: {result}")
    return result


def client():
    clients = json.loads(subprocess.check_output(["hyprctl", "clients", "-j"], text=True))
    return next((item for item in clients if item.get("pid") == TARGET_PID), None)


def window_state():
    item = client()
    if item is None:
        return None
    return {
        "pid": item["pid"],
        "address": item["address"],
        "workspace": item["workspace"],
        "at": item["at"],
        "size": item["size"],
        "floating": item["floating"],
        "xwayland": item["xwayland"],
    }


def walk(node):
    yield node
    for index in range(node.get_child_count()):
        child = node.get_child_at_index(index)
        if child:
            yield from walk(child)


def app_node():
    desktop = Atspi.get_desktop(0)
    for index in range(desktop.get_child_count()):
        node = desktop.get_child_at_index(index)
        if node and node.get_name() == "electrocad-workbench-prototype" and node.get_process_id() == TARGET_PID:
            return node
    raise RuntimeError(f"AT-SPI app PID {TARGET_PID} not found")


def nodes():
    return list(walk(app_node()))


def exact(name):
    for node in nodes():
        if node.get_name() == name:
            return node
    raise RuntimeError(f"AT-SPI node not found: {name!r}")


def prefix(name):
    for node in nodes():
        if (node.get_name() or "").startswith(name):
            return node
    raise RuntimeError(f"AT-SPI node prefix not found: {name!r}")


def state(node):
    states = node.get_state_set()
    return {
        "name": node.get_name(),
        "role": node.get_role_name(),
        "enabled": states.contains(Atspi.StateType.ENABLED),
        "sensitive": states.contains(Atspi.StateType.SENSITIVE),
        "focused": states.contains(Atspi.StateType.FOCUSED),
        "showing": states.contains(Atspi.StateType.SHOWING),
        "visible": states.contains(Atspi.StateType.VISIBLE),
    }


def bounds(node):
    rect = Atspi.Component.get_extents(node, Atspi.CoordType.SCREEN)
    return {"x": rect.x, "y": rect.y, "width": rect.width, "height": rect.height}


def relevant_snapshot():
    rows = []
    prefixes = (
        "Run #",
        "Sample ",
        "Previous retained simulation sample",
        "Next retained simulation sample",
        "Show exact sample values",
        "Hide exact sample values",
        "Current chart,",
        "Terminal/load chart,",
        "Wire temp chart,",
        "Complete ·",
        "Energy",
        "Input energy",
        "Output energy",
        "Stored energy",
        "Dissipated energy",
        "Conservation",
        "Residual",
        "Ledger",
        "Battery",
        "Load",
        "Outbound",
        "Return",
        "Absolute simulation target time",
    )
    for node in nodes():
        name = node.get_name() or ""
        if name.startswith(prefixes):
            row = state(node)
            if node.get_role_name() == "entry":
                try:
                    row["value"] = Atspi.Text.get_text(node, 0, -1)
                except Exception:
                    pass
            try:
                description = node.get_description()
                if description:
                    row["description"] = description
            except Exception:
                pass
            rows.append(row)
    return rows


def send_key(key, mods=""):
    code = (
        'hl.dispatch(hl.dsp.send_shortcut({window="'
        + WINDOW
        + '",mods='
        + json.dumps(mods)
        + ',key='
        + json.dumps(key)
        + '}))'
    )
    started = mono()
    hypr_eval(code)
    return {"started_ns": started, "returned_ns": mono(), "key": key, "mods": mods}


def set_target_and_run(target, label):
    existing = relevant_snapshot()
    sample = next((row["name"] for row in existing if row["name"].startswith(f"Sample {target} of {target}")), None)
    status = next((row["name"] for row in existing if row["name"] == f"Complete · reached t = {target:.3f} s"), None)
    chart_reports = [row for row in existing if row["role"] == "panel" and " chart," in row["name"]]
    if sample and status:
        emit("simulation-existing", label=label, sample=sample, status=status,
             report_count=target, results_and_ledger=existing, window=window_state())
        return
    if sample and chart_reports and all(f"{target} reports," in row["name"] for row in chart_reports):
        status = next((row["name"] for row in existing if row["name"].startswith("Run Until unavailable")), None)
        emit("simulation-existing", label=label, sample=sample, status=status,
             report_count=target, result_run_was_completed_before_test=True,
             results_and_ledger=existing, window=window_state())
        return
    entry = exact("Absolute simulation target time in seconds")
    focused = entry.grab_focus()
    if not focused:
        raise RuntimeError("could not focus simulation target entry")
    time.sleep(0.2)
    send_key("a", "CTRL")
    time.sleep(0.1)
    for char in str(target):
        send_key(char)
        time.sleep(0.08)
    value = Atspi.Text.get_text(entry, 0, -1)
    emit("target-entry", label=label, target=target, actual=value, state=state(entry))
    if value != str(target):
        raise RuntimeError(f"target entry mismatch: {value!r}")
    try:
        run = exact("Run Until")
    except RuntimeError:
        current = relevant_snapshot()
        sample = next((row["name"] for row in current if row["name"].startswith("Sample 2 of 2")), None)
        status = next((row["name"] for row in current if row["name"] == "Complete · reached t = 2.000 s"), None)
        if sample and status:
            emit("simulation-existing", label=label, sample=sample, status=status,
                 report_count=2, results_and_ledger=current, window=window_state())
            return
        raise
    count = run.get_n_actions()
    ok = count > 0 and run.do_action(0)
    emit("run-click", label=label, action_count=count, ok=bool(ok), state=state(run))
    if not ok:
        raise RuntimeError("Run Until action did not dispatch")
    expected_sample = f"Sample {target} of {target}"
    expected_status = f"Complete · reached t = {target:.3f} s"
    start = mono()
    deadline = time.monotonic() + 30
    while time.monotonic() < deadline:
        current = relevant_snapshot()
        sample = next((row["name"] for row in current if row["name"].startswith(expected_sample)), None)
        status = next((row["name"] for row in current if row["name"] == expected_status), None)
        if sample and status:
            emit("simulation-complete", label=label, elapsed_ms=(mono() - start) / 1e6,
                 sample=sample, status=status, report_count=target,
                 results_and_ledger=current, window=window_state())
            return
        time.sleep(0.1)
    raise TimeoutError(f"did not complete at t={target}s; labels={relevant_snapshot()!r}")


def capture(label):
    assert WINDOW_RECT is not None
    path = ROOT / f"{label}.png"
    subprocess.run(["grim", "-g", WINDOW_RECT, str(path)], check=True)
    return str(path)


def resize_window(width, height, label):
    global WINDOW_RECT
    info = client()
    if info is None:
        raise RuntimeError("target workbench window disappeared")
    address = "address:" + info["address"]
    hypr_eval(
        "hl.dispatch(hl.dsp.window.resize({window=\""
        + address
        + f"\",x={width},y={height},relative=false}}))"
    )
    hypr_eval(
        "hl.dispatch(hl.dsp.window.move({window=\""
        + address
        + ",x=100,y=100,relative=false}))"
    )
    time.sleep(0.7)
    WINDOW_RECT = f"100,100 {width}x{height}"
    state_now = window_state()
    if state_now["size"] != [width, height] or state_now["at"] != [100, 100]:
        raise RuntimeError(f"window did not reach requested geometry: {state_now!r}")
    emit("window-size", label=label, window=state_now)


def scroll_to_sample_inspector():
    up_steps = 0
    while up_steps < 12:
        if any((node.get_name() or "") in ("Results scroll position: top", "Results scroll position: all visible") for node in nodes()):
            break
        up = exact("Scroll Results upward")
        if not up.do_action(0):
            break
        up_steps += 1
        time.sleep(0.12)
    down = exact("Scroll Results downward")
    if not down.do_action(0):
        raise RuntimeError("could not reveal sample inspector from Results top")
    time.sleep(0.25)
    sample = exact("Show exact sample values")
    positions = [node.get_name() for node in nodes() if (node.get_name() or "").startswith("Results scroll position:")]
    return {"up_steps_to_top": up_steps, "one_step_down": True, "position": positions, "bounds": bounds(sample)}


def run_pointer_test(width, height, ordinal):
    label = f"{width}x{height}"
    set_target_and_run(2, label)
    time.sleep(0.4)
    path_results = capture(f"{ordinal}-results-complete-{label}")
    scrolled = scroll_to_sample_inspector()
    previous = exact("Previous retained simulation sample")
    previous_rect = bounds(previous)
    details = exact("Show exact sample values")
    details_focus_ok = details.grab_focus()
    time.sleep(0.5)
    # Focusing the details control must not modify the selected report.
    focused = [state(node) for node in nodes() if node.get_state_set().contains(Atspi.StateType.FOCUSED)]
    before = {
        "sample_and_results": relevant_snapshot(),
        "other_results_control_focus": state(details),
        "all_focused_nodes": focused,
        "previous": state(previous),
        "previous_bounds": bounds(previous),
        "details_bounds": bounds(details),
        "scrolled_to_inspector": scrolled,
        "window": window_state(),
    }
    if not details_focus_ok or not state(details)["focused"]:
        raise RuntimeError(f"could not establish focus on another Results control: {before!r}")
    if not state(previous)["enabled"]:
        raise RuntimeError(f"Previous was not enabled at sample 2: {before!r}")
    if before["previous_bounds"]["width"] <= 0 or before["previous_bounds"]["height"] <= 0:
        raise RuntimeError(f"Previous has no pointer bounds: {before!r}")
    before_shot = capture(f"{ordinal}-before-pointer-{label}")
    emit("before-pointer", label=label, screenshot=before_shot, focus_ok=bool(details_focus_ok), state=before)

    # GPUI's AccessKit extents here are surface-relative despite requesting
    # SCREEN coordinates. Translate through the Hyprland client origin.
    window_origin = window_state()["at"]
    center_x = window_origin[0] + previous_rect["x"] + previous_rect["width"] // 2
    center_y = window_origin[1] + previous_rect["y"] + previous_rect["height"] // 2
    move_code = f"hl.dispatch(hl.dsp.cursor.move({{x={center_x},y={center_y}}}))"
    move_start = mono()
    hypr_eval(move_code)
    move_return = mono()
    time.sleep(0.2)
    cursor_pos = subprocess.check_output(["hyprctl", "cursorpos", "-j"], text=True).strip()
    click_start = mono()
    hypr_eval(
        'hl.dispatch(hl.dsp.send_shortcut({window="'
        + WINDOW
        + '",mods="",key="mouse:272"}))'
    )
    click_return = mono()
    time.sleep(0.75)

    after_previous = prefix("Previous retained simulation sample")
    after_next = prefix("Next retained simulation sample")
    after_details = None
    try:
        after_details = exact("Show exact sample values")
    except RuntimeError:
        after_details = exact("Hide exact sample values")
    focused_after = [state(node) for node in nodes() if node.get_state_set().contains(Atspi.StateType.FOCUSED)]
    after = {
        "sample_and_results": relevant_snapshot(),
        "previous": state(after_previous),
        "next": state(after_next),
        "other_results_control": state(after_details),
        "all_focused_nodes": focused_after,
        "previous_bounds": bounds(after_previous),
        "next_bounds": bounds(after_next),
        "window": window_state(),
    }
    # Move the injected cursor away after the single click so the settled
    # screenshot shows focus styling without a hover highlight on these controls.
    hypr_eval("hl.dispatch(hl.dsp.cursor.move({x=3500,y=2000}))")
    time.sleep(0.2)
    after_shot = capture(f"{ordinal}-after-pointer-{label}")
    emit(
        "pointer-activation-result",
        label=label,
        injected_pointer=True,
        physical_pointer=False,
        click_count=1,
        pointer_target="Previous retained simulation sample",
        pointer_center={"x": center_x, "y": center_y},
        accessibility_bounds_origin=window_origin,
        cursor_position_before_click=cursor_pos,
        cursor_move={"started_ns": move_start, "returned_ns": move_return},
        click={"started_ns": click_start, "returned_ns": click_return, "dispatch": "mouse:272"},
        screenshot_before=before_shot,
        screenshot_after=after_shot,
        before=before,
        after=after,
    )


def main():
    global WINDOW, WINDOW_RECT
    info = client()
    if info is None:
        raise RuntimeError(f"no Hyprland client for PID {TARGET_PID}")
    WINDOW = "address:" + info["address"]
    WINDOW_RECT = f"{info['at'][0]},{info['at'][1]} {info['size'][0]}x{info['size'][1]}"
    Atspi.init()
    time.sleep(0.4)
    emit("session-start", window=window_state(), atspi_enabled=subprocess.check_output([
        "gdbus", "call", "--session", "--dest", "org.a11y.Bus", "--object-path", "/org/a11y/bus",
        "--method", "org.freedesktop.DBus.Properties.Get", "org.a11y.Status", "IsEnabled"
    ], text=True).strip())
    requested = sys.argv[2] if len(sys.argv) > 2 else "both"
    if requested in ("both", "1000"):
        run_pointer_test(1000, 700, "01")
    if requested in ("both", "1256"):
        if window_state()["size"] != [1256, 756]:
            resize_window(1256, 756, "wide")
        run_pointer_test(1256, 756, "02")
    emit("session-complete", window=window_state(), atspi_enabled=subprocess.check_output([
        "gdbus", "call", "--session", "--dest", "org.a11y.Bus", "--object-path", "/org/a11y/bus",
        "--method", "org.freedesktop.DBus.Properties.Get", "org.a11y.Status", "IsEnabled"
    ], text=True).strip())


try:
    subprocess.run([
        "gdbus", "call", "--session", "--dest", "org.a11y.Bus", "--object-path", "/org/a11y/bus",
        "--method", "org.freedesktop.DBus.Properties.Set", "org.a11y.Status", "IsEnabled", "<true>"
    ], check=True, stdout=subprocess.DEVNULL)
    main()
finally:
    subprocess.run([
        "gdbus", "call", "--session", "--dest", "org.a11y.Bus", "--object-path", "/org/a11y/bus",
        "--method", "org.freedesktop.DBus.Properties.Set", "org.a11y.Status", "IsEnabled", "<false>"
    ], stdout=subprocess.DEVNULL, check=False)
    print(json.dumps({
        "action": "cleanup-atspi",
        "atspi_enabled": subprocess.check_output([
            "gdbus", "call", "--session", "--dest", "org.a11y.Bus", "--object-path", "/org/a11y/bus",
            "--method", "org.freedesktop.DBus.Properties.Get", "org.a11y.Status", "IsEnabled"
        ], text=True).strip(),
        "workspace": subprocess.check_output(["hyprctl", "activeworkspace", "-j"], text=True).strip(),
        "window": window_state(),
    }, ensure_ascii=False), flush=True)
