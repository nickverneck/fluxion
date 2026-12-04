#!/usr/bin/python3
"""Drive one isolated post-focus-fix native Wayland acceptance run."""

import json
import os
import subprocess
import threading
import time
from pathlib import Path

import gi

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi, GLib


ROOT = Path(os.environ.get("EC_POST_FOCUS_OUTPUT", Path(__file__).resolve().parent))
ROOT.mkdir(parents=True, exist_ok=True)
APP_NAME = "electrocad-workbench-prototype"
TARGET_PID = 264906
WINDOW = "address:0x55a37f5c2d00"
WINDOW_RECT = "100,100 1256x756"
FOCUS_EVENTS = []
EVENT_LOCK = threading.Lock()


def mono():
    return time.monotonic_ns()


def log(row):
    print(json.dumps(row, ensure_ascii=False), flush=True)


def walk(node):
    yield node
    for index in range(node.get_child_count()):
        child = node.get_child_at_index(index)
        if child:
            yield from walk(child)


def app_node():
    desktop = Atspi.get_desktop(0)
    for index in range(desktop.get_child_count()):
        candidate = desktop.get_child_at_index(index)
        if (
            candidate
            and candidate.get_name() == APP_NAME
            and candidate.get_process_id() == TARGET_PID
        ):
            return candidate
    raise RuntimeError(f"AT-SPI app PID {TARGET_PID} not found")


def nodes():
    return list(walk(app_node()))


def find_exact(name):
    for node in nodes():
        if node.get_name() == name:
            return node
    raise RuntimeError(f"AT-SPI exact name not found: {name!r}")


def find_prefix(prefix):
    for node in nodes():
        if (node.get_name() or "").startswith(prefix):
            return node
    raise RuntimeError(f"AT-SPI prefix not found: {prefix!r}")


def entry_value(node):
    try:
        return Atspi.Text.get_text(node, 0, -1)
    except Exception:
        return None


def focused_nodes(candidates):
    return [
        {"name": node.get_name(), "role": node.get_role_name()}
        for node in candidates
        if node.get_state_set().contains(Atspi.StateType.FOCUSED)
    ]


def send_key(key, mods=""):
    command = (
        "hl.dispatch(hl.dsp.send_shortcut({window=\""
        + WINDOW
        + "\",mods="
        + json.dumps(mods)
        + ",key="
        + json.dumps(key)
        + "}))"
    )
    started = mono()
    result = subprocess.check_output(["hyprctl", "eval", command], text=True).strip()
    returned = mono()
    if result != "ok":
        raise RuntimeError(f"Hyprland shortcut dispatch failed: {result}")
    return started, returned


def click(name):
    node = find_exact(name)
    action_count = node.get_n_actions()
    ok = action_count > 0 and node.do_action(0)
    log({"action": "click", "name": name, "count": action_count, "ok": bool(ok), "at_ns": mono()})
    if not ok:
        raise RuntimeError(f"AT-SPI click failed for {name!r}")
    return node


def set_entry(name, value):
    node = find_exact(name)
    ok = node.grab_focus()
    log({"action": "focus-entry", "name": name, "ok": bool(ok), "before": entry_value(node), "at_ns": mono()})
    if not ok:
        raise RuntimeError(f"could not focus {name!r}")
    time.sleep(0.3)
    send_key("a", "CTRL")
    time.sleep(0.1)
    for character in value:
        send_key(character)
        time.sleep(0.1)
    actual = entry_value(node)
    log({"action": "entry-value", "name": name, "expected": value, "actual": actual, "at_ns": mono()})
    if actual != value:
        raise RuntimeError(f"entry mismatch for {name!r}: {actual!r} != {value!r}")


def labels():
    result = []
    for node in nodes():
        name = node.get_name() or ""
        if name.startswith((
            "Battery capacity",
            "Apply battery capacity",
            "Absolute simulation target time",
            "Run Until",
            "Show Results view",
            "Current chart,",
            "Terminal/load chart,",
            "Wire temp chart,",
            "Sample ",
            "Complete ·",
        )):
            result.append({
                "name": name,
                "role": node.get_role_name(),
                "focused": node.get_state_set().contains(Atspi.StateType.FOCUSED),
                "selected": node.get_state_set().contains(Atspi.StateType.SELECTED),
                "enabled": node.get_state_set().contains(Atspi.StateType.ENABLED),
                **({"value": entry_value(node)} if node.get_role_name() == "entry" else {}),
            })
    return result


def wait_complete(target, timeout_s=240):
    sample_prefix = f"Sample {target} of {target}"
    complete_status = f"Complete · reached t = {target:.3f} s"
    started = mono()
    deadline = time.monotonic() + timeout_s
    last_log_ns = 0
    while time.monotonic() < deadline:
        current = labels()
        sample = next((item["name"] for item in current if item["name"].startswith(sample_prefix)), None)
        status = next((item["name"] for item in current if item["name"] == complete_status), None)
        if sample and status:
            log({"action": "simulation-complete", "sample": sample, "status": status,
                 "elapsed_ms": (mono() - started) / 1e6, "at_ns": mono()})
            return
        now = mono()
        if now - last_log_ns >= 5_000_000_000:
            log({"action": "simulation-progress", "sample": sample, "status": status,
                 "elapsed_ms": (now - started) / 1e6, "at_ns": now})
            last_log_ns = now
        time.sleep(0.25)
    raise TimeoutError(f"run to {target}s did not finish; last UI state={current!r}")


def screenshot(label):
    path = ROOT / f"{label}.png"
    started = mono()
    subprocess.run(["grim", "-g", WINDOW_RECT, str(path)], check=True)
    ended = mono()
    return {"path": str(path), "start_ns": started, "end_ns": ended,
            "elapsed_ms": (ended - started) / 1e6}


def on_focus(event, _data=None):
    try:
        record = {"event_ns": mono(), "type": event.type,
                  "name": event.source.get_name() if event.source else None,
                  "detail1": event.detail1, "detail2": event.detail2}
    except Exception as error:
        record = {"event_ns": mono(), "error": repr(error)}
    with EVENT_LOCK:
        FOCUS_EVENTS.append(record)


def capture_transition(label, step, key, mods, destination, header, chart, candidate_nodes, dispatch_start, dispatch_return):
    capture_deadline = dispatch_start + 270_000_000
    remaining = capture_deadline - mono()
    if remaining > 0:
        time.sleep(remaining / 1e9)
    image = screenshot(f"{label}-{step:02d}-{key.lower()}-{mods.lower() or 'forward'}-270ms")
    deadline = dispatch_start + 300_000_000
    remaining = deadline - mono()
    if remaining > 0:
        time.sleep(remaining / 1e9)
    focus_at_300 = focused_nodes(candidate_nodes)
    with EVENT_LOCK:
        events = [event for event in FOCUS_EVENTS if dispatch_start <= event["event_ns"] <= deadline]
    expected = next((event for event in events if event.get("detail1") == 1 and event.get("name") == destination), None)
    observed_target = any(item["name"] == destination for item in focus_at_300)
    result = {
        "action": "key-result", "label": label, "step": step, "key": key, "mods": mods,
        "expected_focus": destination, "dispatch_start_ns": dispatch_start,
        "dispatch_return_ns": dispatch_return, "dispatch_ms": (dispatch_return-dispatch_start)/1e6,
        "focus_at_300ms": focus_at_300,
        "expected_focus_event_by_300ms": expected,
        "event_latency_ms": (expected["event_ns"]-dispatch_start)/1e6 if expected else None,
        "expected_focus_at_300ms": observed_target,
        "visible_capture": image,
        "current_chart_bounds_screen": bounds(chart),
        "at_ns": mono(),
    }
    log(result)
    return result


def bounds(node):
    rect = Atspi.Component.get_extents(node, Atspi.CoordType.SCREEN)
    return {"x": rect.x, "y": rect.y, "width": rect.width, "height": rect.height}


def run_focus_tests():
    header = find_exact("Show Results view")
    chart = find_prefix("Current chart, Circuit current,")
    voltage = find_prefix("Terminal/load chart, Battery terminal, Load,")
    temperature = find_prefix("Wire temp chart,")
    candidates = [header, chart, voltage, temperature]

    header.grab_focus()
    time.sleep(0.2)
    started, returned = send_key("Tab")
    isolated = capture_transition("isolated", 1, "Tab", "", chart.get_name(), header, chart, candidates, started, returned)
    with EVENT_LOCK:
        event_start = len(FOCUS_EVENTS)
    time.sleep(max(0.0, (started + 1_000_000_000 - mono()) / 1e9))
    isolated["focus_at_1s"] = focused_nodes(candidates)
    isolated["one_second_capture"] = screenshot("isolated-tab-1s")
    with EVENT_LOCK:
        isolated["events_through_1s"] = list(FOCUS_EVENTS[event_start:])
    log({"action": "isolated-final", **isolated})

    rapid_rows = []
    header.grab_focus()
    time.sleep(0.2)
    sequence = [("Tab", ""), ("Tab", "SHIFT"), ("Tab", "")]
    for repetition in range(1, 4):
        for step, (key, mods) in enumerate(sequence, 1):
            before = focused_nodes(candidates)
            current_name = before[0]["name"] if len(before) == 1 else None
            current_index = next((i for i, node in enumerate(candidates) if node.get_name() == current_name), None)
            delta = -1 if mods else 1
            destination_node = candidates[current_index + delta] if current_index is not None and 0 <= current_index + delta < len(candidates) else None
            if destination_node is None:
                raise RuntimeError(f"cannot compute next focus for {before!r}")
            started, returned = send_key(key, mods)
            row = capture_transition(f"rapid-{repetition}", step, key, mods, destination_node.get_name(), header, chart, candidates, started, returned)
            row["focus_before"] = before
            rapid_rows.append(row)
    log({"action": "rapid-summary", "total": len(rapid_rows),
         "expected_atspi_by_300ms": sum(row["expected_focus_at_300ms"] for row in rapid_rows),
         "chart_target_steps": [row["step"] for row in rapid_rows if row["expected_focus"].startswith("Current chart,")],
         "event_latencies_ms": [row["event_latency_ms"] for row in rapid_rows],
         "capture_files": [row["visible_capture"]["path"] for row in rapid_rows], "at_ns": mono()})

    settled = []
    header.grab_focus()
    time.sleep(0.2)
    for step, (key, mods) in enumerate([("Tab", ""), ("Tab", ""), ("Tab", "SHIFT")], 1):
        before = focused_nodes(candidates)
        started, returned = send_key(key, mods)
        time.sleep(1.0)
        after = focused_nodes(candidates)
        with EVENT_LOCK:
            events = [event for event in FOCUS_EVENTS if started <= event["event_ns"] <= mono()]
        gain = next((event for event in events if event.get("detail1") == 1), None)
        shot = screenshot(f"settled-{step}")
        row = {"action": "settled-key", "step": step, "key": key, "mods": mods,
               "before": before, "after": after,
               "dispatch_ms": (returned-started)/1e6,
               "first_focus_event_ms": (gain["event_ns"]-started)/1e6 if gain else None,
               "focus_event": gain, "screenshot": shot, "at_ns": mono()}
        settled.append(row)
        log(row)
    return isolated, rapid_rows, settled


def main():
    Atspi.init()
    listener = Atspi.EventListener.new(on_focus, None)
    registered = listener.register("object:state-changed:focused")
    loop = GLib.MainLoop()
    threading.Thread(target=loop.run, daemon=True).start()
    time.sleep(0.2)
    app = app_node()
    log({"action": "session-start", "listener_registered": bool(registered),
         "app_name": app.get_name(), "app_pid": app.get_process_id(),
         "window": WINDOW, "bounds": hypr_window(), "labels": labels(), "at_ns": mono()})
    set_entry("Battery capacity in amp-hours", "1000")
    click("Apply battery capacity")
    time.sleep(0.4)
    set_entry("Absolute simulation target time in seconds", "700000")
    click("Run Until")
    wait_complete(700000)
    time.sleep(0.5)
    run_image = screenshot("high-complete-700000-1256x756")
    log({"action": "high-run-complete", "run_label": "Run #1", "report_count": 700000,
         "screenshot": run_image, "labels": labels(), "window": hypr_window(), "at_ns": mono()})
    results = find_exact("Show Results view")
    if not results.get_state_set().contains(Atspi.StateType.SELECTED):
        click("Show Results view")
        time.sleep(0.6)
    charts = [item["name"] for item in labels() if item["name"].startswith(("Current chart,", "Terminal/load chart,", "Wire temp chart,"))]
    if len(charts) != 3 or not all("700000 reports" in name for name in charts):
        raise RuntimeError(f"completed 700k chart tree not ready: {charts!r}")
    time.sleep(0.5)
    log({"action": "pre-focus-state", "labels": labels(), "at_ns": mono()})
    isolated, rapid, settled = run_focus_tests()
    log({"action": "session-end", "isolated": isolated,
         "rapid_count": len(rapid), "settled": settled,
         "window": hypr_window(), "at_ns": mono()})
    listener.deregister("object:state-changed:focused")
    loop.quit()


def hypr_window():
    clients = json.loads(subprocess.check_output(["hyprctl", "clients", "-j"], text=True))
    client = next((item for item in clients if item.get("pid") == TARGET_PID), None)
    if not client:
        return None
    return {key: client.get(key) for key in ("address", "workspace", "at", "size", "floating", "xwayland")}


if __name__ == "__main__":
    main()
