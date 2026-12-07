#!/usr/bin/env python3
import json
from pathlib import Path

root = Path(__file__).resolve().parent
before = json.loads((root / "before.json").read_text())
after = json.loads((root / "after.json").read_text())
keys = sorted((set(before) | set(after)) - {"label"})
different = [key for key in keys if before.get(key) != after.get(key)]
report = [
    "Native Wayland cleanup validation",
    "",
    "Compared exactly: " + ", ".join(keys),
    "All exact comparisons pass: " + str(not different),
    "Before clients: "
    + ", ".join(
        f"{item['class']} pid={item['pid']} at={item['at']} size={item['size']}"
        for item in before["clients"]
    ),
    "After clients: "
    + ", ".join(
        f"{item['class']} pid={item['pid']} at={item['at']} size={item['size']}"
        for item in after["clients"]
    ),
    "Before/after cursor: " + before["cursor"] + " / " + after["cursor"],
    "Accessibility before/after: "
    + f"toolkit={before['toolkit_accessibility']}/{after['toolkit_accessibility']}, "
    + f"screen_reader={before['screen_reader']}/{after['screen_reader']}, "
    + f"AT-SPI={before['atspi_enabled']}/{after['atspi_enabled']}",
    "Hyprland configuration SHA-256: " + str(after["hyprland_config_sha256"]),
]
if different:
    report.extend(["", "Differences:"])
    report.extend(f"- {key}: before={before.get(key)!r}; after={after.get(key)!r}" for key in different)
(root / "cleanup-validation.txt").write_text("\n".join(report) + "\n")
print("\n".join(report))
raise SystemExit(0 if not different else 1)
