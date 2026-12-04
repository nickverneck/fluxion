#!/usr/bin/python3
"""Native Wayland route-control visibility/focus check for the disposable Workbench."""

import json
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent
LIVE_HELPERS = Path(
    "/home/nick/dev/fluxion/docs/ux-evidence/"
    "full-workbench-task-critic-wayland-2026-12-04/live"
)
sys.path.insert(0, str(LIVE_HELPERS))
import task_driver as d  # noqa: E402

d.ROOT = ROOT
d.PID = 13721
d.WINDOW = "address:0x556bfae08480"


def emit(name, **payload):
    payload = {"label": name, "at_ns": time.monotonic_ns(), **payload}
    (ROOT / "compact-layout-log.jsonl").open("a").write(
        json.dumps(payload, ensure_ascii=False) + "\n"
    )
    print(json.dumps(payload, ensure_ascii=False), flush=True)


def exact(prefix):
    return next(n for n in d.nodes() if d.name(n) == prefix)


def starts(prefix):
    return next(n for n in d.nodes() if d.name(n).startswith(prefix))


def route_state(label, width, height, immediate=False):
    stem = f"{label}-{width}x{height}"
    screenshot_path = ROOT / f"{stem}.png"
    t_before_capture = time.monotonic_ns()
    d.screenshot(stem, width, height)
    t_after_capture = time.monotonic_ns()
    rows = []
    prefixes = (
        "Saved · Outbound ·",
        "Inspect local route around Outbound wire",
        "Show Outbound wire route point controls",
        "Outbound wire route point number",
        "Go to Outbound wire route point",
        "Previous point before",
        "Next point after",
        "Outbound wire point ",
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
    for node in d.nodes():
        name = d.name(node)
        if name.startswith(prefixes):
            rows.append(d.row(node))
    client = d.win()
    data = {
        "label": label,
        "immediate_capture": immediate,
        "capture_started_ns": t_before_capture,
        "capture_finished_ns": t_after_capture,
        "window": {
            "pid": client["pid"],
            "address": client["address"],
            "workspace": client["workspace"],
            "at": client["at"],
            "size": client["size"],
            "xwayland": client["xwayland"],
        },
        "elements": rows,
        "screenshot": str(screenshot_path),
    }
    (ROOT / f"{stem}.json").write_text(
        json.dumps(data, ensure_ascii=False, indent=2) + "\n"
    )
    emit(label, immediate=immediate, route_state=rows, window=data["window"], screenshot=str(screenshot_path))
    return rows


def activate(node, label, width, height, immediate=True, settled=True):
    action_count = node.get_n_actions()
    started = time.monotonic_ns()
    ok = action_count > 0
    if ok:
        # Use the compositor's native Wayland virtual pointer for activation.
        # A first AT-SPI Action.Click after the P36 context reflow returned true
        # but left selection at P36. Subsequent AT-SPI clicks worked, so the
        # pointer path is used consistently for deterministic navigation.
        d.pointer_click(node)
    returned = time.monotonic_ns()
    emit("activation", mechanism="hyprland-virtual-pointer", action=label, action_count=action_count, ok=bool(ok), started_ns=started, returned_ns=returned)
    if not ok:
        raise RuntimeError(f"AT-SPI action failed: {label}")
    if immediate:
        route_state(f"{label}-immediate", width, height, immediate=True)
    if settled:
        time.sleep(0.45)
        route_state(f"{label}-settled", width, height)


def point_number():
    return exact("Outbound wire route point number")


def set_point(value):
    node = point_number()
    if not node.grab_focus():
        raise RuntimeError("could not focus the visible Point number entry")
    time.sleep(0.15)
    d.send_key("a", "CTRL")
    time.sleep(0.08)
    for char in str(value):
        d.send_key(char)
        time.sleep(0.08)
    # GPUI replaces the AccessKit node when the entry changes. Reacquire it
    # before reading Text; reading through the stale object can return empty
    # despite the new value being painted and present in the updated tree.
    time.sleep(0.12)
    current = point_number()
    actual = d.Atspi.Text.get_text(current, 0, -1)
    if actual != str(value):
        raise RuntimeError(f"point number entry mismatch: requested {value}, got {actual!r}")


def reveal_controls(width, height):
    node = exact("Show Outbound wire route point controls")
    activate(node, "reveal-controls", width, height, immediate=False, settled=False)
    # The reveal action's focus target and all point-control extents are captured
    # once after the action's own prepaint has completed.
    time.sleep(0.45)
    route_state("reveal-controls-settled", width, height)


def go_to(value, width, height, capture_immediate=True):
    set_point(value)
    node = exact("Go to Outbound wire route point")
    activate(node, f"go-p{value}", width, height, immediate=capture_immediate, settled=True)
    pnum = point_number()
    if not pnum.get_state_set().contains(d.Atspi.StateType.FOCUSED):
        raise AssertionError(f"successful Go P{value} did not retain focus on Point number")
    if d.name(starts("Saved · Outbound ·")) != f"Saved · Outbound · P{value}/70":
        raise AssertionError(f"Go did not select P{value}: {d.name(starts('Saved · Outbound ·'))}")
    emit("go-focus-contract", target=value, point_number=d.row(pnum), x_coordinate=d.row(exact(f"Outbound wire point {value} X coordinate in metres")))


def move_point(direction, target, width, height, immediate=True):
    prefix = "Next point after" if direction == "next" else "Previous point before"
    node = starts(prefix)
    activate(node, f"{direction}-p{target}", width, height, immediate=immediate, settled=True)
    saved = d.name(starts("Saved · Outbound ·"))
    if saved != f"Saved · Outbound · P{target}/70":
        raise AssertionError(f"{direction} reached {saved}, expected P{target}")
    expected_focus = starts(prefix)
    if not expected_focus.get_state_set().contains(d.Atspi.StateType.FOCUSED):
        # Accessible names are refreshed on navigation; inspect the currently
        # focused Next/Previous control by its unchanged role/name prefix.
        candidates = [n for n in d.nodes() if d.name(n).startswith(prefix)]
        if not any(n.get_state_set().contains(d.Atspi.StateType.FOCUSED) for n in candidates):
            raise AssertionError(f"focus did not remain on {direction} after reaching P{target}")
    emit("navigation-focus-contract", direction=direction, point=target, state=d.row(expected_focus))


def check_size(width, height):
    d.resize(width, height)
    if not any(d.name(n) == "Show Viewport view" for n in d.nodes()):
        d.click_action("Show Viewport view")
        time.sleep(0.3)
    # Return focus to Point number and reveal the group before the test run.
    reveal_controls(width, height)
    route_state("point-controls-baseline", width, height)
    for node in [point_number(), exact("Go to Outbound wire route point"), starts("Previous point before"), starts("Next point after")]:
        print("CONTROL", d.row(node), flush=True)

    go_to(36, width, height)
    move_point("next", 37, width, height)
    move_point("previous", 36, width, height)
    go_to(65, width, height)
    move_point("next", 66, width, height)
    move_point("previous", 65, width, height)

    # Direct focus of the coordinate editor is a separate, explicit path. It
    # must still exist and expose its field to AT-SPI after Go now keeps focus
    # on Point number for the compact navigation group.
    x = exact("Outbound wire point 65 X coordinate in metres")
    focused = x.grab_focus()
    time.sleep(0.45)
    coord_row = d.row(x)
    route_state("coordinate-x-focus-p65", width, height)
    if not focused or not coord_row["focused"]:
        raise AssertionError(f"P65 X coordinate could not receive focus: {coord_row}")
    emit("coordinate-reachability", ok=bool(focused), x=coord_row)
    # End the size pass with the navigational controls revealed and Point
    # number focused, ready for the next resize.
    reveal_controls(width, height)


def main():
    initial = d.relevant()
    if not any(r["name"] == "Complete · reached t = 3.000 s" for r in initial):
        raise AssertionError("expected completed 3-second result before route testing")
    d.save_relevant("run-and-energy-baseline")
    check_size(1000, 700)
    check_size(1256, 756)
    final = d.relevant()
    d.save_relevant("run-and-energy-final")
    if not any(r["name"] == "Complete · reached t = 3.000 s" for r in final):
        raise AssertionError("route navigation changed the completed simulation status")
    emit("session-complete", results_and_energy=final, atspi_enabled=True)


if __name__ == "__main__":
    main()
