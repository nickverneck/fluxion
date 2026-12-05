#!/usr/bin/env python3
import datetime
import json
import subprocess
import time
from pathlib import Path
import gi

gi.require_version('Atspi', '2.0')
from gi.repository import Atspi

ROOT = Path(__file__).resolve().parent
PID = int((ROOT / 'launcher-pid.txt').read_text().strip())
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
    raise RuntimeError('Workbench is absent from the AT-SPI tree')

def walk(node):
    yield node
    for i in range(node.get_child_count()):
        child = node.get_child_at_index(i)
        if child:
            yield from walk(child)

def nodes():
    return list(walk(app()))

def name(node):
    try:
        return node.get_name() or ''
    except Exception:
        return ''

def state(node):
    states = node.get_state_set()
    return {label: states.contains(getattr(Atspi.StateType, enum)) for label, enum in [('focused','FOCUSED'),('enabled','ENABLED'),('showing','SHOWING'),('selected','SELECTED')]}

def row(node):
    result = {'name': name(node), 'role': node.get_role_name(), **state(node)}
    try:
        b = Atspi.Component.get_extents(node, Atspi.CoordType.SCREEN)
        result['extents'] = [b.x, b.y, b.width, b.height]
    except Exception:
        pass
    try:
        description = node.get_description()
        if description:
            result['description'] = description
    except Exception:
        pass
    return result

def exact(target):
    for node in nodes():
        if name(node) == target:
            return node
    raise RuntimeError(f'missing AT-SPI node: {target!r}')

def prefix(target):
    for node in nodes():
        if name(node).startswith(target):
            return node
    raise RuntimeError(f'missing AT-SPI prefix: {target!r}')

def snapshot(label):
    data = []
    for node in nodes():
        if name(node):
            data.append(row(node))
    output = {'label': label, 'window': client(), 'nodes': data}
    (ROOT / f'{label}.json').write_text(json.dumps(output, indent=2, ensure_ascii=False) + '\n')
    log('snapshot', label=label, nodes=len(data), client=client())
    return data

def click(target):
    node = exact(target)
    count = node.get_n_actions()
    ok = count > 0 and node.do_action(0)
    log('atspi-action', target=target, action_count=count, ok=bool(ok), state=row(node))
    if not ok:
        raise RuntimeError(f'AT-SPI activation failed: {target}')
    time.sleep(.35)

def send_key(key, mods=''):
    c = client()
    address = 'address:' + c['address']
    hypr('hl.dispatch(hl.dsp.send_shortcut({window=' + json.dumps(address) + ',mods=' + json.dumps(mods) + ',key=' + json.dumps(key) + '}))')
    log('key', key=key, mods=mods, window=address)
    time.sleep(.08)

def type_text(value):
    mapping = {'/':'slash', '.':'period', '-':'minus', '_':'minus', ' ':'space', ':':'semicolon'}
    for ch in value:
        if ch in mapping:
            send_key(mapping[ch], 'SHIFT' if ch == '_' else '')
        elif ch.isalpha() and ch.isupper():
            send_key(ch.lower(), 'SHIFT')
        else:
            send_key(ch)

def capture(label, width, height):
    path = ROOT / f'{label}.png'
    subprocess.run(['grim', '-g', f'100,100 {width}x{height}', str(path)], check=True)
    log('screenshot', label=label, path=str(path), client=client())

def resize(width, height):
    c = client()
    address = 'address:' + c['address']
    for code in [
        f'hl.dispatch(hl.dsp.window.resize({{window={json.dumps(address)},x={width},y={height},relative=false}}))',
        f'hl.dispatch(hl.dsp.window.move({{window={json.dumps(address)},x=100,y=100,relative=false}}))',
    ]:
        hypr(code)
    time.sleep(.8)
    c = client()
    if c['size'] != [width, height] or c['at'] != [100, 100] or c['xwayland']:
        raise RuntimeError(f'unexpected geometry/backend: {c}')
    log('resize', client=c)

if __name__ == '__main__':
    log('session-start', atspi='enabled', toolkit_accessibility='true', screen_reader='false', client=client())
    snapshot('initial-tree-1256x756')
    capture('initial-view-1256x756', 1256, 756)
    click('Open project')
    time.sleep(1)
    desktop = Atspi.get_desktop(0)
    dialogs = []
    for i in range(desktop.get_child_count()):
        n = desktop.get_child_at_index(i)
        try: dialogs.append({'name':n.get_name(),'role':n.get_role_name(),'pid':n.get_process_id()})
        except Exception as e: dialogs.append({'error':repr(e)})
    log('post-open-desktop', children=dialogs, clients=json.loads(subprocess.check_output(['hyprctl','clients','-j'],text=True)))
    snapshot('open-dialog-or-state')
    capture('open-dialog-or-state-1256x756',1256,756)
