#!/usr/bin/env python3
import datetime
import json
import subprocess
import sys
import time
from pathlib import Path

OUT = Path('/tmp/electrocad-window-exit-release-2026-12-04')
ADDR = 'address:0x556bfafb14f0'
ORIGIN_X = 100
ORIGIN_Y = 100
LOG = OUT / 'input-log.txt'


def record(message):
    stamp = datetime.datetime.now().astimezone().isoformat(timespec='milliseconds')
    with LOG.open('a') as f:
        f.write(f'{stamp} {message}\n')


def hypr_lua(code, label):
    record(f'Lua dispatch {label}: {code}')
    result = subprocess.run(['hyprctl', 'eval', code], text=True, capture_output=True, check=True)
    record(f'  hyprctl output: {result.stdout.strip()}')


def move(x, y, label):
    hypr_lua(f'hl.dispatch(hl.dsp.cursor.move({{x={x},y={y}}}))', f'cursor move {label} to global logical ({x},{y})')
    time.sleep(0.15)


def button(state, label):
    hypr_lua(f'hl.dispatch(hl.dsp.send_key_state({{key="mouse:272",state="{state}",mods=""}}))', f'left button {state} {label}')
    time.sleep(0.12)


def capture(width, height, name):
    path = OUT / name
    geo = f'{ORIGIN_X},{ORIGIN_Y} {width}x{height}'
    record(f'grim capture {name} from global logical region {geo}; cursor inclusion off')
    subprocess.run(['grim', '-g', geo, str(path)], check=True)


def save_client(label):
    path = OUT / f'client-{label}.json'
    raw = subprocess.check_output(['hyprctl', 'clients', '-j'], text=True)
    clients = json.loads(raw)
    client = next(x for x in clients if x['address'] == '0x556bfafb14f0')
    path.write_text(json.dumps(client, indent=2) + '\n')
    record(f'client snapshot {label}: at={client["at"]}, size={client["size"]}, xwayland={client["xwayland"]}, workspace={client["workspace"]["name"]}')
    return client


def main(width, height):
    client = save_client(f'{width}-before')
    if client['at'] != [ORIGIN_X, ORIGIN_Y] or client['size'] != [width, height] or client['xwayland']:
        raise RuntimeError(f'Unexpected client geometry/platform: {client}')

    # First test: canvas drag starts in blank 3D viewport and crosses the
    # right client edge while button 1 remains down.
    move(3500, 2000, 'cursor-away-before-canvas-drag')
    capture(width, height, f'{width}-before-canvas-drag.png')
    start_local_x = 270 if width == 1256 else 200
    start = (ORIGIN_X + start_local_x, ORIGIN_Y + 200)
    outside = (ORIGIN_X + width + 1, ORIGIN_Y + 200)
    record(f'canvas start local ({start_local_x},200), global {start}; blank viewport grid area (no rendered object under point)')
    record(f'outside release target global {outside}; exactly 1 logical pixel past the client right edge x={ORIGIN_X + width}, same y')
    move(*start, 'canvas-start')
    button('down', 'canvas-start')
    move(*outside, 'while-left-held-to-outside-client')
    record(f'held-state cursor observed at {subprocess.check_output(["hyprctl","cursorpos"],text=True).strip()}')
    capture(width, height, f'{width}-held-outside-before-release.png')
    save_client(f'{width}-held-outside')
    button('up', 'outside-client')
    move(3500, 2000, 'cursor-away-after-canvas-drag')
    capture(width, height, f'{width}-after-canvas-drag.png')
    save_client(f'{width}-after-canvas-drag')

    # Second test: three-logical-pixel movement starts in the blank rightmost
    # property-pane margin, 2 px inside the client boundary, and ends 1 px out.
    edge_start = (ORIGIN_X + width - 2, ORIGIN_Y + 300)
    edge_outside = (ORIGIN_X + width + 1, ORIGIN_Y + 300)
    capture(width, height, f'{width}-before-subthreshold-edge.png')
    record(f'subthreshold edge start global {edge_start} (client-relative {(width-2,300)}); blank right margin of Properties pane')
    record(f'subthreshold release global {edge_outside} (client-relative {(width+1,300)}), movement=3 logical px < 4 px drag threshold; 1 px past right client edge')
    move(*edge_start, 'subthreshold-window-edge-start')
    button('down', 'subthreshold-window-edge-start')
    move(*edge_outside, 'subthreshold-window-edge-outside-while-held')
    record(f'subthreshold held-state cursor observed at {subprocess.check_output(["hyprctl","cursorpos"],text=True).strip()}')
    capture(width, height, f'{width}-subthreshold-held-outside.png')
    button('up', 'subthreshold-outside-client')
    move(3500, 2000, 'cursor-away-after-subthreshold-edge')
    capture(width, height, f'{width}-after-subthreshold-edge.png')
    save_client(f'{width}-after-subthreshold-edge')


if __name__ == '__main__':
    main(int(sys.argv[1]), int(sys.argv[2]))
