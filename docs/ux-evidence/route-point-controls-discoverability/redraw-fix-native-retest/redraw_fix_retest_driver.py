#!/usr/bin/env python3
"""Fresh native Wayland retest for the route-controls redraw fix.

Run with PYTHONDONTWRITEBYTECODE=1 so the imported shared driver does not
create a cache in its source directory. All driver output is rooted here.
"""

import json
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent
HELPERS = Path(__file__).resolve().parents[4] / "docs" / "ux-evidence" / "full-workbench-task-critic-wayland-2026-12-04" / "live"
sys.path.insert(0, str(HELPERS))
import task_driver as d  # noqa: E402

d.ROOT = ROOT
d.PID = 16313
d.WINDOW = "address:0x556bfae08480"

PREFIXES = (
    "Saved · Outbound ·",
    "Inspect local route around Outbound wire",
    "Show Outbound wire route point controls",
    "Outbound wire route point number",
    "Go to Outbound wire route point",
    "Previous point before",
    "Next point after",
    "Complete · reached t =",
    "Sample 3 of 3",
    "Current chart,",
    "Terminal/load chart,",
    "Wire temp chart,",
    "Battery chemical decrease:",
    "Battery internal-resistance heat:",
    "Load energy:",
    "Wire stored heat",
    "Net wire-to-ambient convection",
    "Numerical residual:",
)


def emit(event, **fields):
    row = {"event": event, "at_ns": time.monotonic_ns(), **fields}
    with (ROOT / "retest-log.jsonl").open("a", encoding="utf-8") as stream:
        stream.write(json.dumps(row, ensure_ascii=False) + "\n")
    print(json.dumps(row, ensure_ascii=False), flush=True)


def exact(name):
    return next(node for node in d.nodes() if d.name(node) == name)


def starts(prefix):
    return next(node for node in d.nodes() if d.name(node).startswith(prefix))


def capture(label, width, height, immediate=False):
    stem = f"{label}-{width}x{height}"
    started = time.monotonic_ns()
    screenshot = d.screenshot(stem, width, height)
    finished = time.monotonic_ns()
    rows = [d.row(node) for node in d.nodes() if d.name(node).startswith(PREFIXES)]
    client = d.win()
    result = {
        "label": label,
        "immediate": immediate,
        "capture_started_ns": started,
        "capture_finished_ns": finished,
        "window": {key: client[key] for key in ("pid", "address", "workspace", "at", "size", "xwayland")},
        "elements": rows,
        "screenshot": str(screenshot),
    }
    (ROOT / f"{stem}.json").write_text(json.dumps(result, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    emit("capture", label=label, immediate=immediate, window=result["window"], elements=rows, screenshot=str(screenshot))
    return rows


def set_point_number(value):
    target = str(value)
    field = exact("Outbound wire route point number")
    if not field.grab_focus():
        raise RuntimeError("could not focus the visible Point number field")
    time.sleep(0.12)
    d.send_key("a", "CTRL")
    time.sleep(0.08)
    for char in target:
        d.send_key(char)
        time.sleep(0.08)
    deadline = time.monotonic() + 2.0
    while time.monotonic() < deadline:
        current = exact("Outbound wire route point number")
        actual = d.Atspi.Text.get_text(current, 0, -1)
        if actual == target:
            emit("point-number-entry", requested=value, actual=actual, state=d.row(current))
            return
        time.sleep(0.05)
    raise AssertionError(f"Point number did not accept {target}; last value {actual!r}")


def click_and_capture(label, node, width, height, settle=True):
    d.pointer_click(node)
    capture(f"{label}-immediate", width, height, immediate=True)
    if settle:
        # No pointer or keyboard event is sent during this interval.
        time.sleep(0.45)
        return capture(f"{label}-settled", width, height)
    return []


def go(value, width, height):
    set_point_number(value)
    node = exact("Go to Outbound wire route point")
    rows = click_and_capture(f"go-p{value}", node, width, height)
    saved = d.name(starts("Saved · Outbound ·"))
    if saved != f"Saved · Outbound · P{value}/70":
        raise AssertionError(f"Go landed at {saved!r}, expected P{value}")
    current_field = exact("Outbound wire route point number")
    if not d.row(current_field)["focused"]:
        raise AssertionError(f"Point number lost focus after Go P{value}: {d.row(current_field)}")
    emit("go-contract", point=value, saved=saved, field=d.row(current_field), rows=rows)


def move(direction, target, width, height):
    prefix = "Next point after" if direction == "next" else "Previous point before"
    rows = click_and_capture(f"{direction}-p{target}", starts(prefix), width, height)
    saved = d.name(starts("Saved · Outbound ·"))
    if saved != f"Saved · Outbound · P{target}/70":
        raise AssertionError(f"{direction} landed at {saved!r}, expected P{target}")
    focused = [row for row in rows if row["name"].startswith(prefix) and row["focused"]]
    if not focused:
        focused = [d.row(node) for node in d.nodes() if d.name(node).startswith(prefix) and d.row(node)["focused"]]
    if not focused:
        raise AssertionError(f"focus did not follow {direction} to P{target}")
    emit("navigation-contract", direction=direction, point=target, saved=saved, focused=focused[0])


def resize(width, height):
    d.resize(width, height)
    client = d.win()
    emit("resize-confirmed", window={key: client[key] for key in ("pid", "address", "at", "size", "xwayland")})


def full_group_rows(rows):
    names = (
        "Outbound wire route point number",
        "Go to Outbound wire route point",
        "Previous point before",
        "Next point after",
    )
    selected = []
    for prefix in names:
        match = next((row for row in rows if row["name"].startswith(prefix)), None)
        if match is None:
            raise AssertionError(f"missing visible point control {prefix!r}")
        selected.append(match)
    return selected


def check_viewport(label, width, height):
    rows = capture(label, width, height)
    controls = full_group_rows(rows)
    # The Properties content viewport ends at 480 px in the 1000×700 layout
    # and at 536 px in the 1256×756 layout (same 220 px lower workbench region).
    panel_bottom = height - 220
    outside = [
        row for row in controls
        if row["extents"]["y"] < 70 or row["extents"]["y"] + row["extents"]["height"] > panel_bottom
    ]
    if outside:
        raise AssertionError(f"controls outside Properties bounds (bottom={panel_bottom}): {outside}")
    emit("group-visible-no-extra-input", label=label, panel_bottom=panel_bottom, controls=controls)


def check_size(width, height):
    resize(width, height)
    # Pinned action stays visible and the shortest visible labels remain apart.
    capture("route-actions", width, height)
    reveal = exact("Show Outbound wire route point controls")
    click_and_capture("point-controls-reveal", reveal, width, height)
    field = exact("Outbound wire route point number")
    if not d.row(field)["focused"]:
        raise AssertionError("Point controls action should focus Point number")
    full_group_rows(capture("revealed-group", width, height))

    go(36, width, height)
    check_viewport("p36-after-go", width, height)
    move("next", 37, width, height)
    check_viewport("p37-after-next", width, height)
    move("previous", 36, width, height)
    check_viewport("p36-after-previous", width, height)

    # Critical path: no second activation of Point controls and no input at all
    # between Go returning and the immediate/450 ms settled captures.
    go(65, width, height)
    check_viewport("p65-direct-go-no-extra-input", width, height)
    move("next", 66, width, height)
    check_viewport("p66-after-next", width, height)
    move("previous", 65, width, height)
    check_viewport("p65-after-previous", width, height)


def main():
    window = d.win()
    if window["size"] != [1000, 700] or window["workspace"]["name"] != "4" or window["xwayland"]:
        raise AssertionError(f"unexpected test window: {window}")
    if d.Atspi.Text.get_text(exact("Project name"), 0, -1) != "70 point outbound context UX fixture":
        raise AssertionError("the expected saved 70-point fixture is not loaded")
    if not any(row["name"] == "Complete · reached t = 3.000 s" for row in d.relevant()):
        raise AssertionError("expected completed 3-second result before the retest")

    # Snapshot the Results and energy baseline, then return to the viewport.
    results_button = exact("Show Results view")
    d.pointer_click(results_button)
    time.sleep(0.35)
    baseline = d.relevant()
    d.save_relevant("run-and-energy-baseline")
    d.screenshot("results-baseline-1000x700", 1000, 700)
    viewport_button = exact("Show Viewport view")
    d.pointer_click(viewport_button)
    time.sleep(0.35)

    for width, height in ((1000, 700), (1256, 756)):
        check_size(width, height)

    # Read the same retained results/energy values after all route navigation.
    d.pointer_click(exact("Show Results view"))
    time.sleep(0.35)
    final = d.relevant()
    d.save_relevant("run-and-energy-final")
    d.screenshot("results-final-1256x756", 1256, 756)
    # Window-size changes legitimately move and resize accessibility nodes.
    # Compare their stable accessible labels, which include the run status,
    # sample time, plotted ranges and exact energy-ledger values.
    baseline_values = sorted(row["name"] for row in baseline)
    final_values = sorted(row["name"] for row in final)
    if baseline_values != final_values:
        raise AssertionError(
            "route navigation changed retained Results/energy values: "
            f"{baseline_values!r} != {final_values!r}"
        )
    emit("results-preserved", baseline_values=baseline_values, final_values=final_values, equal=True)


if __name__ == "__main__":
    main()
