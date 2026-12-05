#!/usr/bin/env python3
import datetime
import json
import subprocess
import sys
import time
from pathlib import Path
import gi

gi.require_version('Atspi', '2.0')
from gi.repository import Atspi

ROOT = Path(__file__).resolve().parent
PID = 240441
Atspi.init()

def log(event, **data):
    row = {'at': datetime.datetime.now().astimezone().isoformat(timespec='milliseconds'), 'event': event, **data}
    with (ROOT / 'task-log.jsonl').open('a', encoding='utf-8') as stream:
        stream.write(json.dumps(row, ensure_ascii=False) + '\n')
    print(json.dumps(row, ensure_ascii=False), flush=True)

def hypr(code):
    result = subprocess.run(['hyprctl', 'eval', code], text=True, capture_output=True)
    output = (result.stdout + result.stderr).strip()
    if result.returncode or result.stdout.strip() != 'ok':
        raise RuntimeError(output)
    return output

def client():
    rows = json.loads(subprocess.check_output(['hyprctl', 'clients', '-j'], text=True))
    return next((row for row in rows if row.get('pid') == PID), None)

def app():
    desktop = Atspi.get_desktop(0)
    for i in range(desktop.get_child_count()):
        node = desktop.get_child_at_index(i)
        if node:
            try:
                if node.get_process_id() == PID:
                    return node
            except Exception:
                pass
    raise RuntimeError('Workbench is absent from AT-SPI tree')

def walk(node):
    yield node
    for i in range(node.get_child_count()):
        child = node.get_child_at_index(i)
        if child:
            yield from walk(child)

def nodes():
    return list(walk(app()))

def name(node):
    try: return node.get_name() or ''
    except Exception: return ''

def row(node):
    states = node.get_state_set()
    result = {'name': name(node), 'role': node.get_role_name(),
              'focused': states.contains(Atspi.StateType.FOCUSED),
              'enabled': states.contains(Atspi.StateType.ENABLED),
              'showing': states.contains(Atspi.StateType.SHOWING),
              'selected': states.contains(Atspi.StateType.SELECTED)}
    try:
        b = Atspi.Component.get_extents(node, Atspi.CoordType.SCREEN)
        result['extents'] = [b.x, b.y, b.width, b.height]
    except Exception: pass
    try:
        desc = node.get_description()
        if desc: result['description'] = desc
    except Exception: pass
    return result

def match(target, prefix=False):
    for node in nodes():
        value = name(node)
        if (value.startswith(target) if prefix else value == target):
            return node
    raise RuntimeError(f'missing AT-SPI node: {target!r}')

def snapshot(label):
    data = [row(n) for n in nodes() if name(n)]
    output = {'label': label, 'window': client(), 'nodes': data}
    (ROOT / f'{label}.json').write_text(json.dumps(output, indent=2, ensure_ascii=False)+'\n')
    log('snapshot', label=label, nodes=len(data), client=client())

def click(target, prefix=False):
    n = match(target, prefix)
    count = n.get_n_actions()
    ok = count > 0 and n.do_action(0)
    log('atspi-action', target=target, action_count=count, ok=bool(ok), node=row(n))
    if not ok: raise RuntimeError(f'activation failed: {target}')
    time.sleep(.5)

def send_key(key, mods=''):
    c = client()
    address = 'address:' + c['address']
    hypr('hl.dispatch(hl.dsp.send_shortcut({window='+json.dumps(address)+',mods='+json.dumps(mods)+',key='+json.dumps(key)+'}))')
    log('key', key=key, mods=mods, window=address)
    time.sleep(.12)

def resize(width, height):
    c = client()
    address = 'address:' + c['address']
    hypr('hl.dispatch(hl.dsp.window.resize({window='+json.dumps(address)+',x='+str(width)+',y='+str(height)+',relative=false}))')
    hypr('hl.dispatch(hl.dsp.window.move({window='+json.dumps(address)+',x=100,y=100,relative=false}))')
    time.sleep(.8)
    c = client()
    if c['size'] != [width, height] or c['at'] != [100, 100] or c['xwayland']:
        raise RuntimeError(f'unexpected window geometry/backend: {c}')
    log('resize', client=c)

def capture(label):
    c = client()
    path = ROOT / f'{label}.png'
    subprocess.run(['grim','-g',f"{c['at'][0]},{c['at'][1]} {c['size'][0]}x{c['size'][1]}",str(path)],check=True)
    log('screenshot',label=label,path=str(path),client=c)

if __name__ == '__main__':
    command=sys.argv[1]
    if command=='snapshot': snapshot(sys.argv[2])
    elif command=='click': click(sys.argv[2])
    elif command=='prefix': click(sys.argv[2],True)
    elif command=='key': send_key(sys.argv[2],sys.argv[3] if len(sys.argv)>3 else '')
    elif command=='resize': resize(int(sys.argv[2]),int(sys.argv[3]))
    elif command=='capture': capture(sys.argv[2])
    elif command=='client': print(json.dumps(client(),indent=2))
    elif command=='nodes': print(json.dumps([row(n) for n in nodes() if name(n)],indent=2,ensure_ascii=False))
    else: raise SystemExit('unknown command')
