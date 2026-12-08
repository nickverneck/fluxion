#!/usr/bin/env python3
import importlib.util, json, os, subprocess, sys, time
from pathlib import Path

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("critic_driver", HERE / "critic_driver.py")
d = importlib.util.module_from_spec(spec)
spec.loader.exec_module(d)

def log(event, **data):
    d.log(event, **data)

def enabled(node):
    return node.get_state_set().contains(d.Atspi.StateType.ENABLED)

def focused(node):
    return node.get_state_set().contains(d.Atspi.StateType.FOCUSED)

def selected(node):
    return node.get_state_set().contains(d.Atspi.StateType.SELECTED)

def click_node(node, event):
    iface = node.get_action_iface()
    names = [iface.get_action_name(i) for i in range(iface.get_n_actions())]
    if not names or not iface.do_action(0):
        raise RuntimeError(f"failed {event} via actions={names}: {d.row(node)}")
    log(event, node=d.row(node), actions=names)

def press_evdev(key):
    cmd = ["/tmp/electrocad-uxinput.py", "key", key]
    r = subprocess.run(cmd, check=True, text=True, capture_output=True)
    log("evdev-key", key=key, stdout=r.stdout.strip(), stderr=r.stderr.strip())

def reset_to_top(case):
    for i in range(32):
        nodes = d.nodes()
        pos = next((d.name(n) for n in nodes if d.name(n).startswith("Results scroll position: ")), None)
        if pos == "Results scroll position: top":
            break
        up = next((n for n in nodes if d.name(n).startswith("Scroll Results upward")), None)
        if up is None or not enabled(up):
            raise RuntimeError(f"cannot reset to top; position={pos}, up={d.row(up) if up else None}")
        click_node(up, "reset-scroll-up")
        time.sleep(.2)
    else:
        raise RuntimeError("Results did not return to top")
    tab = d.find("Show Results view")
    click_node(tab, "focus-results-tab")
    time.sleep(.15)
    nodes = d.nodes()
    pos = next((d.name(n) for n in nodes if d.name(n).startswith("Results scroll position: ")), None)
    if pos != "Results scroll position: top":
        raise RuntimeError(f"tab focus changed scroll position: {pos}")
    d.snapshot(f"{case}-before")
    d.capture(f"{case}-before")

def cpu_ticks(pid):
    s = Path(f"/proc/{pid}/stat").read_text()
    t = s[s.rfind(")") + 2:].split()
    return int(t[11]) + int(t[12])

def validate_snapshot(path, expected_size):
    data = json.loads((HERE / f"{path}.json").read_text())
    names = [n["name"] for n in data["nodes"]]
    def find_prefix(prefix):
        return next((n for n in data["nodes"] if n["name"].startswith(prefix)), None)
    pos = find_prefix("Results scroll position: ")
    up = find_prefix("Scroll Results upward")
    down = find_prefix("Scroll Results downward")
    outbound = find_prefix("Outbound conductor preview, selected")
    field = find_prefix("Local round-conductor surface preview")
    heading = find_prefix("Local round-conductor surface preview")
    caveat = find_prefix("Assumes steady uniform current")
    tiles = [find_prefix(prefix) for prefix in [
        "Jz:", "Electron drift:", "Ez:", "Bθ · self-field:", "Sr · outward +:", "Joule heating:"
    ]]
    assert data["window"]["size"] == list(expected_size), (path, data["window"]["size"])
    assert pos and pos["name"] == "Results scroll position: middle", (path, pos)
    assert up and up["states"]["enabled"] and up["name"] == "Scroll Results upward", (path, up)
    assert down and down["states"]["enabled"] and down["name"] == "Scroll Results downward", (path, down)
    assert outbound and outbound["states"]["selected"] and outbound["states"]["focused"], (path, outbound)
    assert field and caveat and all(tiles), (path, field, caveat, tiles)
    w, h = expected_size
    card_bounds = field["extents"]
    caveat_bounds = caveat["extents"]
    assert card_bounds[0] >= 0 and card_bounds[0] + card_bounds[2] <= w, (path, card_bounds, expected_size)
    assert caveat_bounds[0] >= 0 and caveat_bounds[0] + caveat_bounds[2] <= w, (path, caveat_bounds)
    assert caveat_bounds[1] >= 0 and caveat_bounds[1] + caveat_bounds[3] < h - 180, (path, caveat_bounds, expected_size)
    for tile in tiles:
        x,y,tw,th=tile["extents"]
        assert x >= 0 and y >= 0 and x+tw <= w and y+th < h-180, (path, tile)
    return {
        "snapshot": path,
        "window_size": data["window"]["size"],
        "position": pos["name"],
        "up": up["states"]["enabled"],
        "down": down["states"]["enabled"],
        "selected_radio": outbound["name"],
        "focused_radio": outbound["states"]["focused"],
        "outer_card_bounds": field["extents"],
        "metric_bounds": {tile["name"]: tile["extents"] for tile in tiles},
        "caveat_bounds": caveat["extents"],
        "selected_sample": next((n["name"] for n in data["nodes"] if n["name"].startswith("Sample ") and " of " in n["name"]), None),
    }

def run_case(size, method):
    case = f"{method}-{size[0]}"
    reset_to_top(case)
    if method in ("enter", "space"):
        press_evdev("KEY_TAB")
        time.sleep(.2)
        focus = d.snapshot(f"{case}-field-focused")
        f = next((n for n in focus["nodes"] if n["name"] == "Show local conductor field preview"), None)
        if f is None or not f["states"]["focused"]:
            raise RuntimeError(f"Tab did not focus Field: {f}")
        press_evdev("KEY_ENTER" if method == "enter" else "KEY_SPACE")
    elif method == "pointer":
        node = d.find("Show local conductor field preview")
        b = d.Atspi.Component.get_extents(node, d.Atspi.CoordType.SCREEN)
        c = d.client()
        x = c["at"][0] + b.x + b.width // 2
        y = c["at"][1] + b.y + b.height // 2
        cmd = ["/tmp/electrocad-uxinput.py", "click", str(x), str(y)]
        r = subprocess.run(cmd, check=True, text=True, capture_output=True)
        log("evdev-pointer-click", target=d.row(node), local_bounds=[b.x,b.y,b.width,b.height],
            screen_center=[x,y], stdout=r.stdout.strip(), stderr=r.stderr.strip())
    elif method == "atspi":
        node = d.find("Show local conductor field preview")
        click_node(node, "actual-atspi-click-field")
    else:
        raise RuntimeError(f"unsupported method {method}")

    activated = time.monotonic()
    time.sleep(.25)
    immediate_name = f"{case}-immediate"
    immediate = d.snapshot(immediate_name)
    d.capture(immediate_name)
    checked_immediate = validate_snapshot(immediate_name, size)
    time.sleep(max(0, activated + 1.05 - time.monotonic()))
    delayed_name = f"{case}-plus-1s"
    delayed = d.snapshot(delayed_name)
    d.capture(delayed_name)
    checked_delayed = validate_snapshot(delayed_name, size)

    pid = d.client()["pid"]
    start_ticks = cpu_ticks(pid)
    t0 = time.monotonic()
    time.sleep(3.3)
    elapsed = time.monotonic() - t0
    end_ticks = cpu_ticks(pid)
    delta = end_ticks - start_ticks
    idle = {
        "pid": pid, "idle_seconds": elapsed, "cpu_ticks": delta,
        "cpu_seconds": delta / os.sysconf("SC_CLK_TCK"),
        "cpu_percent_one_core": 100 * delta / os.sysconf("SC_CLK_TCK") / elapsed,
    }
    (HERE / f"{case}-idle.json").write_text(json.dumps(idle, indent=2) + "\n")
    idle_name = f"{case}-idle"
    d.snapshot(idle_name)
    checked_idle = validate_snapshot(idle_name, size)
    result = {
        "case": case,
        "immediate": checked_immediate,
        "plus_1s": checked_delayed,
        "idle": checked_idle,
        "idle_cpu": idle,
    }
    (HERE / f"{case}-checks.json").write_text(json.dumps(result, indent=2, ensure_ascii=False) + "\n")
    print(json.dumps(result, indent=2, ensure_ascii=False), flush=True)

if len(sys.argv) != 4 or sys.argv[1] != "run":
    raise SystemExit("usage: fixed_matrix.py run <1000|1256> <enter|space|pointer|atspi>")
width = int(sys.argv[2])
size = (width, 700 if width == 1000 else 756)
run_case(size, sys.argv[3])
