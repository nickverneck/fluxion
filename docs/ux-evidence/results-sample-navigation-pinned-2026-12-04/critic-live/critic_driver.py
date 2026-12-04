#!/usr/bin/python3
import json
import subprocess
import time
from pathlib import Path

import gi

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi


ROOT = Path(__file__).resolve().parent
PID = int((ROOT / "test-pid.txt").read_text().strip())
APP_NAME = "electrocad-workbench-prototype"
WINDOW = None
Atspi.init()


def log(action, **fields):
    row = {"action": action, "at_ns": time.monotonic_ns(), **fields}
    with (ROOT / "critic-log.jsonl").open("a") as out:
        out.write(json.dumps(row, ensure_ascii=False) + "\n")
    print(json.dumps(row, ensure_ascii=False), flush=True)


def client():
    clients = json.loads(subprocess.check_output(["hyprctl", "clients", "-j"], text=True))
    return next((c for c in clients if c["pid"] == PID), None)


def app_node():
    desktop = Atspi.get_desktop(0)
    for i in range(desktop.get_child_count()):
        app = desktop.get_child_at_index(i)
        if app and app.get_name() == APP_NAME and app.get_process_id() == PID:
            return app
    raise RuntimeError(f"AT-SPI application node missing for PID {PID}")


def walk(node, path=""):
    yield path, node
    for i in range(node.get_child_count()):
        child = node.get_child_at_index(i)
        if child:
            yield from walk(child, f"{path}/{i}")


def nodes():
    return [node for _, node in walk(app_node())]


def name(node):
    return node.get_name() or ""


def bounds(node):
    try:
        b = Atspi.Component.get_extents(node, Atspi.CoordType.SCREEN)
        return {"x": b.x, "y": b.y, "width": b.width, "height": b.height}
    except Exception:
        return None


def state(node):
    s = node.get_state_set()
    result = {}
    for key, enum in (
        ("enabled", "ENABLED"),
        ("sensitive", "SENSITIVE"),
        ("focused", "FOCUSED"),
        ("showing", "SHOWING"),
        ("visible", "VISIBLE"),
        ("selected", "SELECTED"),
    ):
        result[key] = s.contains(getattr(Atspi.StateType, enum))
    return result


def row(node, path=None):
    result = {"name": name(node), "role": node.get_role_name(), **state(node)}
    if path is not None:
        result["tree_path"] = path
    b = bounds(node)
    if b:
        result["extents"] = b
    try:
        description = node.get_description()
        if description:
            result["description"] = description
    except Exception:
        pass
    try:
        count = node.get_n_actions()
        result["action_count"] = count
    except Exception:
        pass
    try:
        if node.get_role_name() == "entry":
            result["value"] = Atspi.Text.get_text(node, 0, -1)
    except Exception:
        pass
    return result


def snapshot(label):
    current_client = client()
    tree = [row(node, path) for path, node in walk(app_node()) if name(node)]
    payload = {
        "label": label,
        "pid": PID,
        "window": {
            k: current_client[k]
            for k in ("pid", "address", "workspace", "at", "size", "floating", "xwayland")
        },
        "rows": tree,
    }
    path = ROOT / f"{label}.json"
    path.write_text(json.dumps(payload, ensure_ascii=False, indent=2) + "\n")
    log("tree-snapshot", label=label, path=str(path), row_count=len(tree), window=payload["window"])
    return tree


def find_exact(exact_name):
    matches = [n for n in nodes() if name(n) == exact_name]
    if len(matches) != 1:
        raise RuntimeError(f"expected one node {exact_name!r}, found {len(matches)}")
    return matches[0]


def find_prefix(prefix, role=None):
    matches = [n for n in nodes() if name(n).startswith(prefix) and (role is None or n.get_role_name() == role)]
    if len(matches) != 1:
        raise RuntimeError(f"expected one node with prefix {prefix!r}, found {len(matches)}")
    return matches[0]


def action(node_or_name):
    node = find_exact(node_or_name) if isinstance(node_or_name, str) else node_or_name
    count = node.get_n_actions()
    ok = count > 0 and node.do_action(0)
    log("atspi-action", name=name(node), role=node.get_role_name(), action_count=count, ok=bool(ok), before=row(node))
    if not ok:
        raise RuntimeError(f"AT-SPI action failed: {name(node)!r}")
    time.sleep(0.2)
    return node


def send_key(key, mods=""):
    global WINDOW
    if WINDOW is None:
        WINDOW = "address:" + client()["address"]
    command = "hl.dispatch(hl.dsp.send_shortcut({window=" + json.dumps(WINDOW) + ",mods=" + json.dumps(mods) + ",key=" + json.dumps(key) + "}))"
    result = subprocess.check_output(["hyprctl", "eval", command], text=True).strip()
    if result != "ok":
        raise RuntimeError(f"Hyprland shortcut dispatch failed: {result}")
    log("key", key=key, mods=mods, window=WINDOW)


def set_entry(entry_name, value):
    node = find_exact(entry_name)
    ok = node.grab_focus()
    log("entry-focus", name=entry_name, ok=bool(ok), before=row(node))
    if not ok:
        raise RuntimeError(f"could not focus entry {entry_name!r}")
    time.sleep(0.2)
    send_key("a", "CTRL")
    time.sleep(0.1)
    for ch in value:
        send_key(ch)
        time.sleep(0.08)
    actual = Atspi.Text.get_text(node, 0, -1)
    log("entry-value", name=entry_name, requested=value, actual=actual, after=row(node))
    if actual != value:
        raise RuntimeError(f"entry mismatch {entry_name!r}: {actual!r} != {value!r}")


def screenshot(label, width, height):
    c = client()
    if c["size"] != [width, height] or c["at"] != [100, 100]:
        raise RuntimeError(f"screenshot geometry mismatch: {c['at']}/{c['size']}")
    path = ROOT / f"{label}.png"
    subprocess.run(["grim", "-g", f"100,100 {width}x{height}", str(path)], check=True)
    log("screenshot", label=label, path=str(path), window={"at": c["at"], "size": c["size"], "workspace": c["workspace"]})
    return path


def wait_for_completion():
    deadline = time.monotonic() + 30
    while time.monotonic() < deadline:
        current = [row(n) for n in nodes() if name(n)]
        if any(r["name"] == "Complete · reached t = 3.000 s" for r in current) and any(r["name"].startswith("Sample 3 of 3") for r in current):
            log("run-complete", rows=[r for r in current if r["name"].startswith(("Sample ", "Complete ·", "Load:"))])
            return
        time.sleep(0.1)
    raise TimeoutError("the run did not reach three retained samples at 3 s")


def nav_controls():
    prev = find_prefix("Previous retained simulation sample", "button")
    nxt = find_prefix("Next retained simulation sample", "button")
    return prev, nxt


def scroll_state():
    return find_prefix("Results scroll position:", "panel")


def scroll_button(direction):
    return find_prefix("Scroll Results " + direction, "button")


def ensure_single_nav_controls():
    app_nodes = nodes()
    previous = [n for n in app_nodes if n.get_role_name() == "button" and name(n).startswith("Previous retained simulation sample")]
    next_nodes = [n for n in app_nodes if n.get_role_name() == "button" and name(n).startswith("Next retained simulation sample")]
    if len(previous) != 1 or len(next_nodes) != 1:
        raise AssertionError(f"navigation Button counts are previous={len(previous)}, next={len(next_nodes)}")
    return previous[0], next_nodes[0]


def layout_capture(label, width, height):
    tree = snapshot(label)
    previous, nxt = ensure_single_nav_controls()
    sample = find_prefix("Sample ", "panel")
    scroll = scroll_state()
    up = scroll_button("up")
    down = scroll_button("down")
    summary_names = (
        "Current chart,",
        "Terminal/load chart,",
        "Wire temp chart,",
        "Show exact data details for Current chart",
        "Show exact data details for Terminal/load chart",
        "Show exact data details for Wire temp chart",
        "Show exact sample values",
    )
    summary = [r for r in tree if r["name"].startswith(summary_names)]
    relevant = {
        "label": label,
        "window": {"pid": PID, "at": client()["at"], "size": client()["size"], "workspace": client()["workspace"], "xwayland": client()["xwayland"]},
        "navigation_button_count": {"previous": 1, "next": 1},
        "sample": row(sample),
        "previous": row(previous),
        "next": row(nxt),
        "scroll_position": row(scroll),
        "scroll_up": row(up),
        "scroll_down": row(down),
        "chart_and_disclosure_nodes": summary,
    }
    (ROOT / f"{label}-relevant.json").write_text(json.dumps(relevant, ensure_ascii=False, indent=2) + "\n")
    screenshot(label, width, height)
    nav = [relevant["sample"]["extents"], relevant["previous"]["extents"], relevant["next"]["extents"]]
    assert all(state(x)["showing"] and state(x)["visible"] for x in (sample, previous, nxt)), "a pinned navigation element is not visibly exposed"
    assert all(b and b["width"] > 0 and b["height"] > 0 and b["x"] >= 0 and b["y"] >= 0 and b["x"] + b["width"] <= width and b["y"] + b["height"] <= height for b in nav), f"navigation bounds outside viewport: {nav}"
    log("layout-state", label=label, scroll_position=name(scroll), sample=name(sample), nav_bounds=nav, scroll_bounds=[bounds(up), bounds(down)])
    return relevant


def resize(width, height):
    c = client()
    window = "address:" + c["address"]
    command = "hl.dispatch(hl.dsp.window.resize({window=" + json.dumps(window) + f",x={width},y={height},relative=false}}))"
    result = subprocess.check_output(["hyprctl", "eval", command], text=True).strip()
    if result != "ok":
        raise RuntimeError(f"resize failed: {result}")
    command = "hl.dispatch(hl.dsp.window.move({window=" + json.dumps(window) + ",x=100,y=100,relative=false}))"
    result = subprocess.check_output(["hyprctl", "eval", command], text=True).strip()
    if result != "ok":
        raise RuntimeError(f"move failed: {result}")
    time.sleep(0.6)
    c = client()
    if c["size"] != [width, height] or c["at"] != [100, 100]:
        raise RuntimeError(f"resize/move mismatch: {c['at']}/{c['size']}")
    log("resize", size=[width, height], at=c["at"])


def layout_bounds_signature(relevant):
    return {key: relevant[key]["extents"] for key in ("sample", "previous", "next")}


def scroll_to_end(direction):
    label = "top" if direction == "down" else "bottom"
    history = []
    for _ in range(12):
        current_name = name(scroll_state())
        history.append(current_name)
        if direction == "down" and current_name.endswith("bottom"):
            break
        if direction == "up" and current_name.endswith("top"):
            break
        button = scroll_button(direction)
        if not state(button)["enabled"]:
            break
        action(button)
    else:
        raise RuntimeError(f"Results scroll did not reach {label}: {history}")
    return history


def inspect_size(width, height):
    resize(width, height)
    signatures = []
    snapshots = []
    scroll_to_end("up")
    top = layout_capture(f"results-top-{width}x{height}", width, height)
    signatures.append(layout_bounds_signature(top))
    snapshots.append(top)
    action(scroll_button("down"))
    middle = layout_capture(f"results-middle-{width}x{height}", width, height)
    signatures.append(layout_bounds_signature(middle))
    snapshots.append(middle)
    scroll_to_end("down")
    bottom = layout_capture(f"results-bottom-{width}x{height}", width, height)
    signatures.append(layout_bounds_signature(bottom))
    snapshots.append(bottom)
    if not (signatures[0] == signatures[1] == signatures[2]):
        raise AssertionError(f"navigation row moved while Results scrolled at {width}x{height}: {signatures}")
    log("pinned-row-bounds-equal", size=[width, height], bounds=signatures[0])
    return snapshots


def main():
    c = client()
    if not c or c["xwayland"]:
        raise RuntimeError(f"test window is missing or not native Wayland: {c}")
    log("driver-start", pid=PID, window={"workspace": c["workspace"], "at": c["at"], "size": c["size"], "xwayland": c["xwayland"]})
    snapshot("initial-tree")
    screenshot("initial-1000x700", 1000, 700)

    load = find_prefix("Load:", "tree item")
    pane = find_exact("Design panel")
    pane_bounds = bounds(pane)
    for _ in range(10):
        load_bounds = bounds(load)
        if (
            state(load)["showing"]
            and pane_bounds
            and load_bounds
            and load_bounds["y"] >= pane_bounds["y"]
            and load_bounds["y"] + load_bounds["height"] <= pane_bounds["y"] + pane_bounds["height"]
        ):
            break
        down = find_prefix("Scroll hierarchy downward", "button")
        if not state(down)["enabled"]:
            break
        action(down)
        load = find_prefix("Load:", "tree item")
    load_bounds = bounds(load)
    if not (
        state(load)["showing"]
        and pane_bounds
        and load_bounds
        and load_bounds["y"] >= pane_bounds["y"]
        and load_bounds["y"] + load_bounds["height"] <= pane_bounds["y"] + pane_bounds["height"]
    ):
        raise AssertionError(f"Load hierarchy row never entered the visible pane: {row(load)}, pane={pane_bounds}")
    load_action_ok = load.get_n_actions() > 0 and load.do_action(0)
    time.sleep(0.25)
    log("load-selection", action_ok=bool(load_action_ok), load=row(load), resistance_entry_present=any(name(n) == "Load resistance in ohms" for n in nodes()))
    if not any(name(n) == "Load resistance in ohms" for n in nodes()):
        load.grab_focus()
        send_key("Return")
        time.sleep(0.25)
    set_entry("Load resistance in ohms", "12")
    action("Apply load resistance")
    set_entry("Absolute simulation target time in seconds", "3")
    action("Run Until")
    wait_for_completion()
    time.sleep(0.3)
    after_run = snapshot("run-complete-tree-1000x700")
    screenshot("run-complete-1000x700", 1000, 700)
    if not any(r["name"] == "Show Results view" and r["selected"] for r in after_run):
        action("Show Results view")
        time.sleep(0.2)

    inspect_size(1000, 700)
    snapshot("ledger-before-navigation-1000x700")
    screenshot("ledger-before-navigation-1000x700", 1000, 700)

    scroll_to_end("up")
    action(scroll_button("down"))
    before = layout_capture("navigation-before-focus-1000x700", 1000, 700)
    current_sample = name(find_prefix("Sample ", "panel"))
    assert current_sample.startswith("Sample 3 of 3"), current_sample
    previous, _ = nav_controls()
    focus_ok = previous.grab_focus()
    time.sleep(0.2)
    after_focus_name = name(scroll_state())
    chart_before = [r for r in snapshot("focused-previous-tree-1000x700") if r["name"].startswith("Current chart,")]
    screenshot("focused-previous-1000x700", 1000, 700)
    if not focus_ok or not state(find_prefix("Previous retained simulation sample", "button"))["focused"]:
        raise AssertionError("Previous did not take focus")
    if after_focus_name != name(find_prefix("Results scroll position:", "panel")):
        raise AssertionError("focus changed Results scroll state")
    send_key("Return")
    time.sleep(0.2)
    sample2 = name(find_prefix("Sample ", "panel"))
    if sample2 != "Sample 2 of 3 · t = 2 s":
        raise AssertionError(f"one Previous activation did not select sample 2: {sample2}")
    if name(scroll_state()) != after_focus_name:
        raise AssertionError("keyboard activation of Previous changed Results scroll state")
    chart_after = [r for r in snapshot("after-previous-key-tree-1000x700") if r["name"].startswith("Current chart,")]
    screenshot("after-previous-key-1000x700", 1000, 700)
    log("keyboard-previous-check", focus_ok=bool(focus_ok), sample_before=current_sample, sample_after=sample2, scroll_before=after_focus_name, scroll_after=name(scroll_state()), chart_before=chart_before, chart_after=chart_after)

    next_button = find_prefix("Next retained simulation sample", "button")
    focus_next_ok = next_button.grab_focus()
    before_next_offset = name(scroll_state())
    before_next_chart = [r for r in snapshot("before-next-atspi-tree-1000x700") if r["name"].startswith("Current chart,")]
    action(next_button)
    sample3 = name(find_prefix("Sample ", "panel"))
    after_next_offset = name(scroll_state())
    after_next_chart = [r for r in snapshot("after-next-atspi-tree-1000x700") if r["name"].startswith("Current chart,")]
    if sample3 != "Sample 3 of 3 · t = 3 s":
        raise AssertionError(f"one Next action did not select sample 3: {sample3}")
    if before_next_offset != after_next_offset or before_next_chart != after_next_chart:
        raise AssertionError("AT-SPI Next activation moved Results plots")
    log("atspi-next-no-scroll-check", focus_ok=bool(focus_next_ok), sample_after=sample3, offset_before=before_next_offset, offset_after=after_next_offset, chart_before=before_next_chart, chart_after=after_next_chart)

    previous = find_prefix("Previous retained simulation sample", "button")
    action(previous)
    sample2 = name(find_prefix("Sample ", "panel"))
    if sample2 != "Sample 2 of 3 · t = 2 s":
        raise AssertionError(f"Previous activation did not select sample 2: {sample2}")
    previous = find_prefix("Previous retained simulation sample", "button")
    if not previous.grab_focus():
        raise AssertionError("could not focus Previous at the first-boundary transition")
    action(previous)
    sample1 = name(find_prefix("Sample ", "panel"))
    next_button = find_prefix("Next retained simulation sample", "button")
    previous_boundary = find_prefix("Previous retained simulation sample, unavailable", "button")
    if sample1 != "Sample 1 of 3 · t = 1 s" or state(previous_boundary)["enabled"] or not state(next_button)["enabled"] or not state(next_button)["focused"]:
        raise AssertionError(f"first boundary/focus recovery mismatch: {sample1}, previous={row(previous_boundary)}, next={row(next_button)}")
    log("first-boundary-focus-recovery", sample=sample1, previous=row(previous_boundary), next=row(next_button))
    snapshot("first-boundary-tree-1000x700")
    screenshot("first-boundary-1000x700", 1000, 700)

    action(next_button)
    sample2 = name(find_prefix("Sample ", "panel"))
    if sample2 != "Sample 2 of 3 · t = 2 s":
        raise AssertionError(f"Next activation did not select sample 2: {sample2}")
    next_button = find_prefix("Next retained simulation sample", "button")
    if not next_button.grab_focus():
        raise AssertionError("could not focus Next at the last-boundary transition")
    action(next_button)
    sample3 = name(find_prefix("Sample ", "panel"))
    previous_button = find_prefix("Previous retained simulation sample", "button")
    next_boundary = find_prefix("Next retained simulation sample, unavailable", "button")
    if sample3 != "Sample 3 of 3 · t = 3 s" or state(next_boundary)["enabled"] or not state(previous_button)["enabled"] or not state(previous_button)["focused"]:
        raise AssertionError(f"last boundary/focus recovery mismatch: {sample3}, previous={row(previous_button)}, next={row(next_boundary)}")
    log("last-boundary-focus-recovery", sample=sample3, previous=row(previous_button), next=row(next_boundary))
    snapshot("last-boundary-tree-1000x700")
    screenshot("last-boundary-1000x700", 1000, 700)

    action(previous_button)
    sample2 = name(find_prefix("Sample ", "panel"))
    tree = snapshot("sample-2-exact-before-tree-1000x700")
    button_index = next(i for i, r in enumerate(tree) if r["name"] == "Show exact sample values")
    wire_detail_index = next(i for i, r in enumerate(tree) if r["name"].startswith("Show exact data details for Wire temp chart"))
    if button_index <= wire_detail_index:
        raise AssertionError("exact sample disclosure precedes the chart disclosures in AT-SPI order")
    exact = find_exact("Show exact sample values")
    exact_bounds = bounds(exact)
    if not (exact_bounds and 0 <= exact_bounds["y"] and exact_bounds["y"] + exact_bounds["height"] <= 700):
        for _ in range(8):
            if state(find_exact("Show exact sample values"))["showing"]:
                b = bounds(find_exact("Show exact sample values"))
                if b and 0 <= b["y"] and b["y"] + b["height"] <= 700:
                    break
            action(scroll_button("down"))
        exact_bounds = bounds(find_exact("Show exact sample values"))
    if not (exact_bounds and 0 <= exact_bounds["y"] and exact_bounds["y"] + exact_bounds["height"] <= 700):
        raise AssertionError(f"exact sample disclosure never entered viewport: {exact_bounds}")
    snapshot("sample-2-exact-visible-tree-1000x700")
    screenshot("sample-2-exact-visible-1000x700", 1000, 700)
    action("Show exact sample values")
    exact_text = [r for r in snapshot("sample-2-exact-expanded-tree-1000x700") if r["name"].startswith(("Hide exact sample values", "Sample values")) or "exact shortest" in r.get("description", "")]
    screenshot("sample-2-exact-expanded-1000x700", 1000, 700)
    if not any(r["name"] == "Hide exact sample values" for r in exact_text):
        raise AssertionError("exact sample values disclosure did not open")
    log("exact-disclosure", sample=sample2, tree_index=button_index, wire_detail_index=wire_detail_index, bounds=exact_bounds, text_nodes=exact_text)

    action(find_prefix("Next retained simulation sample", "button"))
    if name(find_prefix("Sample ", "panel")) != "Sample 3 of 3 · t = 3 s":
        raise AssertionError("could not return to final retained sample")
    if any(name(n) == "Hide exact sample values" for n in nodes()):
        action(find_exact("Hide exact sample values"))
    elif any(name(n) == "Show exact sample values" for n in nodes()):
        log("exact-disclosure-closed-on-sample-change")
    else:
        raise AssertionError("exact sample disclosure control disappeared after changing samples")
    scroll_to_end("down")
    final_tree = snapshot("ledger-after-navigation-1000x700")
    screenshot("ledger-after-navigation-1000x700", 1000, 700)
    final_status = next(r for r in final_tree if r["name"] == "Complete · reached t = 3.000 s")
    sample_panel = next(r for r in final_tree if r["name"].startswith("Sample 3 of 3"))
    log("ledger-after-navigation", sample=sample_panel, final_status=final_status, ledger_named_nodes=[r for r in final_tree if any(x in r["name"].lower() for x in ("ledger", "energy", "residual"))])

    inspect_size(1256, 756)
    scroll_to_end("down")
    snapshot("ledger-final-1256x756")
    screenshot("ledger-final-1256x756", 1256, 756)
    log("driver-finished", pid=PID, window=client())


if __name__ == "__main__":
    main()
