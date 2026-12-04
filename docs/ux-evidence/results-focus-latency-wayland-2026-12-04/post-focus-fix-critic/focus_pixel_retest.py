#!/usr/bin/python3
"""Capture the Current chart boundary before the 300 ms input deadline."""

import json
import os
import re
import subprocess
import threading
import time
from pathlib import Path

import gi

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi, GLib

import drive_post_focus as drive


ROOT = Path(os.environ.get("EC_POST_FOCUS_OUTPUT", Path(__file__).resolve().parent))
ROOT.mkdir(parents=True, exist_ok=True)
SCREEN_CROP = "344,221 232x289"  # Current chart bounds + the window's (100,100) origin.
EVENTS = []
LOCK = threading.Lock()


def mono():
    return time.monotonic_ns()


def log(row):
    print(json.dumps(row, ensure_ascii=False), flush=True)


def on_focus(event, _data=None):
    try:
        row = {"event_ns": mono(), "name": event.source.get_name() if event.source else None,
               "detail1": event.detail1, "detail2": event.detail2}
    except Exception as exc:
        row = {"event_ns": mono(), "error": repr(exc)}
    with LOCK:
        EVENTS.append(row)


def await_focus(node, timeout_s=2.0):
    node.grab_focus()
    deadline = time.monotonic() + timeout_s
    while time.monotonic() < deadline:
        if node.get_state_set().contains(Atspi.StateType.FOCUSED):
            return True
        time.sleep(0.01)
    return node.get_state_set().contains(Atspi.StateType.FOCUSED)


def key_and_capture(label, step, key, mods, expected, candidates, start_of_capture_ms=250):
    dispatch_start, dispatch_return = drive.send_key(key, mods)
    capture_at = dispatch_start + start_of_capture_ms * 1_000_000
    remain = capture_at - mono()
    if remain > 0:
        time.sleep(remain / 1e9)
    image = ROOT / f"{label}-{step:02d}-{key.lower()}-{mods.lower() or 'forward'}-capture-{start_of_capture_ms}ms.ppm"
    debug_path = image.with_suffix(".wayland-debug.log")
    capture_start = mono()
    debug_env = dict(os.environ)
    debug_env["WAYLAND_DEBUG"] = "client"
    captured = subprocess.run(["grim", "-t", "ppm", "-g", SCREEN_CROP, str(image)],
                              check=True, env=debug_env, text=True, capture_output=True)
    capture_end = mono()
    debug_path.write_text(captured.stderr)
    presentation = re.search(r"presentation_time\((\d+),\s*(\d+),\s*(\d+)\)", captured.stderr)
    frame_time_ns = None
    if presentation:
        seconds = (int(presentation.group(1)) << 32) + int(presentation.group(2))
        frame_time_ns = seconds * 1_000_000_000 + int(presentation.group(3))

    deadline = dispatch_start + 300_000_000
    remain = deadline - mono()
    if remain > 0:
        time.sleep(remain / 1e9)
    focus_poll_start = mono()
    focused = drive.focused_nodes(candidates)
    focus_poll_end = mono()
    with LOCK:
        events = [row for row in EVENTS if dispatch_start <= row["event_ns"] <= deadline]
    gained = next((row for row in events if row.get("detail1") == 1 and row.get("name") == expected), None)
    result = {
        "action": "pixel-key-result", "label": label, "step": step,
        "key": key, "mods": mods, "expected_focus": expected,
        "dispatch_start_ns": dispatch_start, "dispatch_return_ns": dispatch_return,
        "expected_focus_event_by_300ms": gained,
        "event_latency_ms": (gained["event_ns"] - dispatch_start) / 1e6 if gained else None,
        "focus_poll_start_ns": focus_poll_start, "focus_poll_end_ns": focus_poll_end,
        "focus_at_deadline": focused,
        "matches_expected_by_deadline": any(row["name"] == expected for row in focused),
        "screenshot": str(image), "capture_start_ns": capture_start,
        "capture_end_ns": capture_end,
        "capture_start_ms": (capture_start - dispatch_start) / 1e6,
        "capture_end_ms": (capture_end - dispatch_start) / 1e6,
        "capture_finished_by_deadline": capture_end <= deadline,
        "compositor_presentation_time_ns": frame_time_ns,
        "compositor_frame_offset_ms": (frame_time_ns - dispatch_start) / 1e6 if frame_time_ns else None,
        "compositor_frame_by_deadline": frame_time_ns is not None and frame_time_ns <= deadline,
        "wayland_debug_log": str(debug_path),
        "at_ns": mono(),
    }
    log(result)
    return result


def main():
    Atspi.init()
    listener = Atspi.EventListener.new(on_focus, None)
    registered = listener.register("object:state-changed:focused")
    loop = GLib.MainLoop()
    threading.Thread(target=loop.run, daemon=True).start()
    time.sleep(0.2)

    header = drive.find_exact("Show Results view")
    current = drive.find_prefix("Current chart, Circuit current,")
    voltage = drive.find_prefix("Terminal/load chart, Battery terminal, Load,")
    temperature = drive.find_prefix("Wire temp chart,")
    candidates = [header, current, voltage, temperature]

    subprocess.run(["grim", "-t", "ppm", "-g", SCREEN_CROP, str(ROOT / "warm-crop.ppm")], check=True)
    log({"action": "session-start", "listener_registered": bool(registered),
         "pid": drive.app_node().get_process_id(), "window": drive.hypr_window(),
         "chart_bounds": drive.bounds(current), "crop": SCREEN_CROP,
         "labels": drive.labels(), "at_ns": mono()})

    focus_ok = await_focus(header)
    time.sleep(0.5)
    before = drive.focused_nodes(candidates)
    isolated = key_and_capture("isolated", 1, "Tab", "", current.get_name(), candidates)
    isolated["focus_before"] = before
    log({"action": "isolated-summary", **isolated})

    rapid = []
    sequence = [("Tab", ""), ("Tab", "SHIFT"), ("Tab", "")]
    for repetition in range(1, 4):
        focus_ok = await_focus(header)
        # Allow GPUI's focus layout and repaint to settle before the first key.
        time.sleep(0.5)
        cycle = []
        for step, (key, mods) in enumerate(sequence, 1):
            before = drive.focused_nodes(candidates)
            current_name = before[0]["name"] if len(before) == 1 else None
            index = next((i for i, node in enumerate(candidates) if node.get_name() == current_name), None)
            direction = -1 if mods == "SHIFT" else 1
            if index is None or not 0 <= index + direction < len(candidates):
                raise RuntimeError(f"cannot compute destination from {before!r}")
            destination = candidates[index + direction].get_name()
            row = key_and_capture(f"rapid-{repetition}", step, key, mods, destination, candidates)
            row["focus_before"] = before
            row["cycle_focus_setup_succeeded"] = focus_ok
            cycle.append(row)
            rapid.append(row)
        log({"action": "cycle-summary", "repetition": repetition,
             "focus_setup_succeeded": focus_ok,
             "expected_targets": [row["expected_focus"] for row in cycle],
             "all_focus_events_by_300ms": all(row["expected_focus_event_by_300ms"] for row in cycle),
             "all_screenshots_finished_by_300ms": all(row["capture_finished_by_deadline"] for row in cycle),
             "at_ns": mono()})

    rapid_summary = {
        "action": "rapid-summary", "count": len(rapid),
        "expected_atspi_focus_by_300ms": sum(row["matches_expected_by_deadline"] for row in rapid),
        "pixel_capture_finished_by_300ms": sum(row["capture_finished_by_deadline"] for row in rapid),
        "event_latencies_ms": [row["event_latency_ms"] for row in rapid],
        "images": [row["screenshot"] for row in rapid], "at_ns": mono(),
    }
    log(rapid_summary)

    # A settled traversal verifies the intended Current -> Terminal/load -> Current path.
    await_focus(header)
    time.sleep(0.5)
    started, returned = drive.send_key("Tab")
    time.sleep(1.0)
    start_focus = drive.focused_nodes(candidates)
    started2, returned2 = drive.send_key("Tab")
    time.sleep(1.0)
    terminal_focus = drive.focused_nodes(candidates)
    full2 = ROOT / "settled-current-to-terminal.png"
    subprocess.run(["grim", "-g", drive.WINDOW_RECT, str(full2)], check=True)
    started3, returned3 = drive.send_key("Tab", "SHIFT")
    time.sleep(1.0)
    final_focus = drive.focused_nodes(candidates)
    full3 = ROOT / "settled-terminal-to-current.png"
    subprocess.run(["grim", "-g", drive.WINDOW_RECT, str(full3)], check=True)
    with LOCK:
        event_rows = list(EVENTS)
    log({"action": "settled-traversal", "header_to_current_before": start_focus,
         "current_to_terminal": terminal_focus, "terminal_to_current": final_focus,
         "dispatch_ms": [(returned-started)/1e6, (returned2-started2)/1e6, (returned3-started3)/1e6],
         "events": event_rows, "screenshots": [str(full2), str(full3)],
         "at_ns": mono()})

    listener.deregister("object:state-changed:focused")
    loop.quit()
    log({"action": "session-end", "window": drive.hypr_window(), "at_ns": mono()})


if __name__ == "__main__":
    main()
