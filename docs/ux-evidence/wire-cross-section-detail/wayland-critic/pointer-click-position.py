#!/usr/bin/env python3
"""Inject and record a compositor pointer click at a window-local point."""
import json
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import critic_driver as driver


def main() -> None:
    local_x, local_y = map(int, sys.argv[1:3])
    window = driver.client()
    x, y = window['at'][0] + local_x, window['at'][1] + local_y
    driver.lua(f'hl.dispatch(hl.dsp.cursor.move({{x={x},y={y}}}))',
               f'pointer move to window-local ({local_x},{local_y}) / screen ({x},{y})')
    time.sleep(0.08)
    driver.lua('hl.dispatch(hl.dsp.send_key_state({window=' + json.dumps(driver.address())
               + ',key="mouse:272",state="down",mods=""}))', 'left button down at scene point')
    time.sleep(0.08)
    driver.lua('hl.dispatch(hl.dsp.send_key_state({window=' + json.dumps(driver.address())
               + ',key="mouse:272",state="up",mods=""}))', 'left button up at scene point')
    time.sleep(0.5)
    driver.log('pointer-click-position', window_local=[local_x, local_y],
               screen=[x, y], compositor_injected=True,
               cursor_after=driver.run(['hyprctl', 'cursorpos']))


if __name__ == '__main__':
    main()
