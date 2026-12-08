#!/usr/bin/env python3
import json
import sys
import time

import critic_driver as d
from gi.repository import Atspi


size = sys.argv[1]
prefix = size.replace("x", "x")
expected = [
    "Next retained simulation sample",
    "Current chart, Circuit current",
    "Terminal/load chart, Battery terminal",
    "Wire temp chart, Outbound",
    "Wire current density chart, Outbound",
    "Show exact data details for Current chart",
    "Show exact data details for Terminal/load chart",
    "Show exact data details for Wire temp chart",
    "Show exact data details for Wire current density chart",
    "Show exact sample values",
]
records = []


def focused_rows():
    return [d.row(n) for n in d.nodes() if n.get_state_set().contains(Atspi.StateType.FOCUSED)]


def capture_focus(label, wanted):
    d.snapshot(label)
    d.capture(label)
    rows = focused_rows()
    if len(rows) != 1:
        raise AssertionError(f"expected exactly one focused control at {label}, got {rows}")
    row = rows[0]
    if not row["name"].startswith(wanted):
        raise AssertionError(f"expected focus {wanted!r} at {label}, got {row['name']!r}")
    record = {"label": label, "expected": wanted, "focused": row}
    records.append(record)
    print(json.dumps(record, ensure_ascii=False), flush=True)
    return row


def density_details_open():
    return any(n.get_name() == "Hide exact data details for Wire current density chart" for n in d.nodes())


if density_details_open():
    d.atspi_click("Hide exact data details for Wire current density chart")
d.atspi_click("Previous retained simulation sample")
d.snapshot("focus-start-" + prefix)

for index, wanted in enumerate(expected, start=1):
    d.key("Tab")
    time.sleep(0.25)
    label = f"tab-{index}-{prefix}"
    row = capture_focus(label, wanted)
    if index >= 6:
        # The accessibility extents are the control's painted bounds, including
        # the enlarged 2 px focus border in this build.
        rect = row.get("extents")
        if not rect or rect[2] <= 0 or rect[3] <= 0:
            raise AssertionError(f"missing painted control bounds at {label}: {row}")
    if index == 9:
        # Exercise the real keyboard activation while the disclosure is focused.
        d.key("space")
        time.sleep(0.3)
        d.snapshot("density-details-open-space-" + prefix)
        d.capture("density-details-open-space-" + prefix)
        after = focused_rows()
        expanded_name = "Hide exact data details for Wire current density chart"
        if len(after) != 1 or after[0]["name"] != expanded_name:
            raise AssertionError(f"Space activation moved focus away from density disclosure: {after}")
        records.append({"label": "density-details-open-space-" + prefix, "focused": after[0], "activation": "Space"})
        if not density_details_open():
            raise AssertionError("Space did not open current-density details")

# The tenth Tab above must land on the exact-sample disclosure.
d.key("Tab", "SHIFT")
time.sleep(0.25)
row = capture_focus(
    "shift-tab-back-density-" + prefix,
    "Hide exact data details for Wire current density chart",
)
if not density_details_open():
    raise AssertionError("density details did not remain open after Shift+Tab")

# Close with Space, then reopen via the AT-SPI Click action. Record the focus
# state and bounds after the accessibility activation as a separate path.
d.key("space")
time.sleep(0.25)
if density_details_open():
    raise AssertionError("Space did not close current-density details")
d.atspi_click(expected[8])
time.sleep(0.25)
label = "density-details-open-atspi-" + prefix
d.snapshot(label)
d.capture(label)
rows = focused_rows()
record = {
    "label": label,
    "expected": "Hide exact data details for Wire current density chart",
    "focused_controls": rows,
}
records.append(record)
print(json.dumps(record, ensure_ascii=False), flush=True)
if not density_details_open():
    raise AssertionError("AT-SPI Click did not open current-density details")

(d.OUT / f"focus-retest-{prefix}.json").write_text(
    json.dumps({"size": size, "steps": records}, indent=2, ensure_ascii=False) + "\n",
    encoding="utf-8",
)
