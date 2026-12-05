#!/usr/bin/env python3
import datetime
import subprocess
import time
from pathlib import Path

OUT = Path('/tmp/electrocad-inspector-heading-final-wayland-2026-12-05')
LOG = OUT / 'input-log.txt'
WINDOW = 'address:0x556bfafb14f0'
ORIGIN = (100, 100)

def record(message):
    with LOG.open('a') as f:
        f.write(datetime.datetime.now().astimezone().isoformat(timespec='milliseconds') + ' ' + message + '\n')

def lua(code, label):
    record(f'hyprctl eval {label}: {code}')
    result = subprocess.run(['hyprctl', 'eval', code], capture_output=True, text=True)
    record('  result=' + (result.stdout + result.stderr).strip())
    if result.returncode:
        raise RuntimeError(label + ': ' + result.stderr + result.stdout)

def click(x, y, label):
    lua(f'hl.dispatch(hl.dsp.cursor.move({{x={x},y={y}}}))', label + ' move')
    time.sleep(.15)
    lua('hl.dispatch(hl.dsp.send_key_state({key="mouse:272",state="down",mods=""}))', label + ' left down')
    time.sleep(.12)
    lua('hl.dispatch(hl.dsp.send_key_state({key="mouse:272",state="up",mods=""}))', label + ' left up')
    time.sleep(.35)

def capture(name, width, height):
    x, y = ORIGIN
    record(f'grim -g {x},{y} {width}x{height}, cursor excluded: {name}')
    subprocess.run(['grim', '-g', f'{x},{y} {width}x{height}', str(OUT / name)], check=True)

def scroll_properties_to_bottom(width, height):
    for n in range(10):
        click(1068, 180, f'Properties down {n + 1}/{width}x{height}')

if __name__ == '__main__':
    record('Initial state: built-in demo, Battery selected, no edits or simulation.')
    scroll_properties_to_bottom(1000, 700)
    capture('02-battery-properties-bottom-1000x700.png', 1000, 700)
    click(180, 558, 'select Outbound while Properties is bottom-scrolled 1000x700')
    capture('03-outbound-properties-bottom-1000x700.png', 1000, 700)
    click(196, 434, 'Design hierarchy scroll down 1000x700')
    capture('04-hierarchy-down-1000x700.png', 1000, 700)
