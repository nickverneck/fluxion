#!/usr/bin/env python3
import datetime
import subprocess
import sys
import time
from pathlib import Path

OUT = Path('/tmp/electrocad-inspector-heading-retest-2026-12-05')
LOG = OUT / 'input-log.txt'
WINDOW = 'address:0x556bfafb14f0'
ORIGIN = (100, 100)

def record(s):
    with LOG.open('a') as f:
        f.write(datetime.datetime.now().astimezone().isoformat(timespec='milliseconds') + ' ' + s + '\n')

def lua(code, label):
    record('hyprctl eval ' + label + ': ' + code)
    p = subprocess.run(['hyprctl', 'eval', code], text=True, capture_output=True)
    record('  result=' + p.stdout.strip() + p.stderr.strip())
    if p.returncode:
        raise RuntimeError(p.stderr or p.stdout)

def move(x,y,label):
    lua(f'hl.dispatch(hl.dsp.cursor.move({{x={x},y={y}}}))', f'cursor move {label} ({x},{y})')
    time.sleep(.15)

def click(x,y,label):
    move(x,y,label+' target')
    lua('hl.dispatch(hl.dsp.send_key_state({key="mouse:272",state="down",mods=""}))', label+' left-button down')
    time.sleep(.12)
    lua('hl.dispatch(hl.dsp.send_key_state({key="mouse:272",state="up",mods=""}))', label+' left-button up')
    time.sleep(.3)

def capture(name, w, h):
    x,y = ORIGIN
    path = OUT/name
    record(f'grim client crop global={x},{y} logical={w}x{h}, cursor not included: {name}')
    subprocess.run(['grim','-g',f'{x},{y} {w}x{h}',str(path)],check=True)

def resize(w,h):
    lua(f'hl.dispatch(hl.dsp.window.resize({{window="{WINDOW}",x={w},y={h},relative=false}}))', f'resize window to {w}x{h}')
    time.sleep(.6)
    geo=subprocess.check_output(['hyprctl','-j','clients'],text=True)
    p=OUT/f'clients-{w}x{h}.json'
    p.write_text(geo)
    record(f'saved client metadata {p.name}')

if __name__ == '__main__':
    mode=sys.argv[1]
    if mode=='click':
        click(int(sys.argv[2]),int(sys.argv[3]),sys.argv[4])
    elif mode=='capture':
        capture(sys.argv[2],int(sys.argv[3]),int(sys.argv[4]))
    elif mode=='resize':
        resize(int(sys.argv[2]),int(sys.argv[3]))
