#!/usr/bin/env python3
import json
import sys
import time

import critic_driver as d
from gi.repository import Atspi


size = sys.argv[1]
prefix = size
expected = [
    "Current chart, Circuit current",
    "Terminal/load chart, Battery terminal",
    "Wire temp chart, Outbound",
    "Wire current density chart, Outbound",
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
    rect = row.get("extents")
    if not rect or rect[2] <= 0 or rect[3] <= 0:
        raise AssertionError(f"missing focused chart bounds at {label}: {row}")
    record = {"label": label, "expected": wanted, "focused": row}
    records.append(record)
    print(json.dumps(record, ensure_ascii=False), flush=True)
    return row


# This is an intentional single-sample navigation action to enter the pinned
# Results tab sequence. The following focus-only traversal is state-neutral.
d.atspi_click("Previous retained simulation sample")
d.snapshot("group-focus-start-" + prefix)

# The selected-sample navigation row has a two-button tab stop before charts.
# Previous is focused by the AT-SPI activation above, so the first Tab reaches
# Next and the second Tab reaches the Current chart group.
d.key("Tab")
time.sleep(0.25)
capture_focus(f"group-sample-next-{prefix}", "Next retained simulation sample")

for index, wanted in enumerate(expected, start=1):
    d.key("Tab")
    time.sleep(0.25)
    capture_focus(f"group-tab-{index}-{prefix}", wanted)

for index, wanted in enumerate(reversed(expected[:-1]), start=1):
    d.key("Tab", "SHIFT")
    time.sleep(0.25)
    capture_focus(f"group-shift-tab-{index}-{prefix}", wanted)

# Return to the density group, then traverse its action and disclosure controls.
for _ in range(3):
    d.key("Tab")
    time.sleep(0.18)
capture_focus(f"group-return-density-{prefix}", expected[-1])
d.key("Tab")
time.sleep(0.25)
details = None
for index, wanted in enumerate(
    [
        "Show exact data details for Current chart",
        "Show exact data details for Terminal/load chart",
        "Show exact data details for Wire temp chart",
        "Show exact data details for Wire current density chart",
    ],
    start=1,
):
    if index > 1:
        d.key("Tab")
        time.sleep(0.18)
    details = capture_focus(f"group-details-{index}-{prefix}", wanted)
d.key("Space")
time.sleep(0.3)
d.snapshot(f"density-details-open-{prefix}")
d.capture(f"density-details-open-{prefix}")
rows = focused_rows()
if len(rows) != 1 or rows[0]["name"] != "Hide exact data details for Wire current density chart":
    raise AssertionError(f"Space did not keep focus on expanded density details: {rows}")
records.append({"label": f"density-details-open-{prefix}", "activation": "Space", "focused": rows[0]})

d.key("Tab")
time.sleep(0.25)
capture_focus(f"exact-sample-focus-{prefix}", "Show exact sample values")
d.key("Tab", "SHIFT")
time.sleep(0.25)
capture_focus(f"density-details-return-{prefix}", "Hide exact data details for Wire current density chart")

(d.OUT / f"chart-group-focus-{prefix}.json").write_text(
    json.dumps({"size": size, "steps": records}, indent=2, ensure_ascii=False) + "\n",
    encoding="utf-8",
)
