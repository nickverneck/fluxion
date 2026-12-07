#!/usr/bin/env python3
"""Type a fixture path through the native Workbench keyboard interface."""
import json
import subprocess
import sys
import time

from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import critic_driver as driver


def key(name: str, mods: str = "") -> None:
    address = "address:" + driver.client()["address"]
    code = "hl.dispatch(hl.dsp.send_shortcut({window=" + json.dumps(address)
    code += ",key=" + json.dumps(name) + ",mods=" + json.dumps(mods) + "}))"
    result = subprocess.run(["hyprctl", "eval", code], text=True, capture_output=True)
    if result.returncode or result.stdout.strip() != "ok":
        raise RuntimeError((result.stdout + result.stderr).strip())
    time.sleep(0.08)


def main() -> None:
    path = sys.argv[1]
    key("a", "CTRL")
    for character in path:
        if character == "/":
            name = "slash"
        elif character == ".":
            name = "period"
        elif character == "-":
            name = "minus"
        else:
            name = character
        key(name)
    driver.log("typed-project-path", path=path, character_count=len(path))


if __name__ == "__main__":
    main()
