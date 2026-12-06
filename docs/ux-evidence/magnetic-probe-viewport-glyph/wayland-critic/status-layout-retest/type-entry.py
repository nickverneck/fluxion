#!/usr/bin/env python3
"""Type short numeric probe/simulation entries through native Wayland input."""
import json
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import critic_driver as driver


def key(name: str, mods: str = "") -> None:
    code = ('hl.dispatch(hl.dsp.send_shortcut({window=' + json.dumps(driver.address())
            + ',key=' + json.dumps(name) + ',mods=' + json.dumps(mods) + '}))')
    driver.lua(code, f'keyboard {mods}+{name}')
    time.sleep(0.08)


def main() -> None:
    target, value = sys.argv[1:3]
    driver.atspi_click(target)
    key('a', 'CTRL')
    for char in value:
        name = {'-': 'minus', '.': 'period'}.get(char, char)
        key(name)
    driver.log('typed-entry', target=target, value=value)


if __name__ == '__main__':
    main()
