#!/usr/bin/env python3
import datetime, json, subprocess, time, sys
from pathlib import Path
import gi

gi.require_version('Atspi', '2.0')
from gi.repository import Atspi

OUT = Path(__file__).resolve().parent
Atspi.init()

def stamp():
    return datetime.datetime.now().astimezone().isoformat(timespec='milliseconds')

def run(cmd):
    return subprocess.check_output(cmd, text=True).strip()

def log(event, **data):
    row = {'at': stamp(), 'event': event, **data}
    with (OUT / 'input-log.jsonl').open('a', encoding='utf-8') as f:
        f.write(json.dumps(row, ensure_ascii=False) + '\n')
    print(json.dumps(row, ensure_ascii=False), flush=True)

def clients():
    return json.loads(run(['hyprctl', '-j', 'clients']))

def client():
    rows = [c for c in clients() if c.get('class') == 'com.electrocad.workbench']
    if not rows: raise RuntimeError('Workbench compositor client is absent')
    return rows[-1]

def address(): return 'address:' + client()['address']
def app():
    d = Atspi.get_desktop(0)
    pid = client()['pid']
    for i in range(d.get_child_count()):
        n = d.get_child_at_index(i)
        if n:
            try:
                if n.get_process_id() == pid: return n
            except Exception: pass
    raise RuntimeError(f'Workbench PID {pid} is absent from AT-SPI tree')

def walk(n):
    yield n
    for i in range(n.get_child_count()):
        c = n.get_child_at_index(i)
        if c: yield from walk(c)

def name(n):
    try: return n.get_name() or ''
    except Exception: return ''

def row(n):
    s = n.get_state_set()
    r = {'name': name(n), 'role': n.get_role_name(), 'states': {k: s.contains(v) for k,v in {
        'focused': Atspi.StateType.FOCUSED, 'selected': Atspi.StateType.SELECTED,
        'enabled': Atspi.StateType.ENABLED, 'showing': Atspi.StateType.SHOWING,
        'focusable': Atspi.StateType.FOCUSABLE, 'visible': Atspi.StateType.VISIBLE,
    }.items()}, 'children': n.get_child_count(), 'actions': []}
    try:
        b = Atspi.Component.get_extents(n, Atspi.CoordType.SCREEN)
        r['extents'] = [b.x,b.y,b.width,b.height]
    except Exception: pass
    try:
        d = n.get_description()
        if d: r['description'] = d
    except Exception: pass
    try:
        a = n.get_action_iface()
        r['actions'] = [a.get_action_name(i) for i in range(a.get_n_actions())]
    except Exception: pass
    try:
        t = n.get_text_iface()
        if t:
            count = t.get_character_count()
            if count: r['text'] = t.get_text(0, count)
    except Exception: pass
    return r

def nodes(): return list(walk(app()))

def find(target, prefix=False):
    for n in nodes():
        v = name(n)
        if (v.startswith(target) if prefix else v == target): return n
    raise RuntimeError('AT-SPI node not found: ' + repr(target))

def snapshot(label):
    data = {'label':label, 'captured_at':stamp(), 'window':client(), 'nodes':[row(n) for n in nodes() if name(n)]}
    (OUT / f'{label}.json').write_text(json.dumps(data,indent=2,ensure_ascii=False)+'\n',encoding='utf-8')
    log('snapshot',label=label,node_count=len(data['nodes']),window=data['window'])
    return data

def atspi_click(target, prefix=False):
    n = find(target,prefix); a=n.get_action_iface(); count=a.get_n_actions()
    names=[a.get_action_name(i) for i in range(count)]
    ok=count>0 and a.do_action(0)
    log('atspi-click',target=target,actions=names,ok=bool(ok),node=row(n))
    if not ok: raise RuntimeError('AT-SPI activation failed: '+target)
    time.sleep(.45)

def lua(code, label):
    out=subprocess.check_output(['hyprctl','eval',code],text=True).strip()
    log('hypr-eval',label=label,code=code,result=out)
    if out != 'ok': raise RuntimeError(out)

def key(k, mods=''):
    code='hl.dispatch(hl.dsp.send_shortcut({window='+json.dumps(address())+',key='+json.dumps(k)+',mods='+json.dumps(mods)+'}))'
    lua(code, f'keyboard {mods}+{k}')
    time.sleep(.25)
    log('focus-after-key',key=k,focused=[row(n) for n in nodes() if row(n)['states']['focused']])

def pointer_click_node(target):
    n=find(target); b=Atspi.Component.get_extents(n,Atspi.CoordType.SCREEN)
    c=client()
    # This pinned GPUI/AccessKit bridge reports extents in client-local coordinates.
    x,y=c['at'][0]+b.x+b.width//2,c['at'][1]+b.y+b.height//2
    lua(f'hl.dispatch(hl.dsp.cursor.move({{x={x},y={y}}}))',f'pointer move to {target} center ({x},{y})')
    time.sleep(.1)
    lua('hl.dispatch(hl.dsp.send_key_state({window='+json.dumps(address())+',key="mouse:272",state="down",mods=""}))',f'left pointer down on {target}')
    time.sleep(.1)
    lua('hl.dispatch(hl.dsp.send_key_state({window='+json.dumps(address())+',key="mouse:272",state="up",mods=""}))',f'left pointer up on {target}')
    time.sleep(.45)
    focused=next((n for n in nodes() if n.get_state_set().contains(Atspi.StateType.FOCUSED)),None)
    log('pointer-click',target=target,screen_center=[x,y],focused_node=row(focused) if focused else None)

def capture(label):
    c=client(); x,y=c['at']; w,h=c['size']
    path=OUT/(label+'.png')
    subprocess.run(['grim','-g',f'{x},{y} {w}x{h}',str(path)],check=True)
    log('screenshot',label=label,path=str(path),window=c)

def resize(w,h):
    a=address()
    lua(f'hl.dispatch(hl.dsp.window.resize({{window="{a}",x={w},y={h},relative=false}}))',f'resize to {w}x{h}')
    lua(f'hl.dispatch(hl.dsp.window.move({{window="{a}",x=100,y=100,relative=false}}))','move to (100,100)')
    time.sleep(.9)
    c=client(); log('verified-resize',window=c)
    if c['size'] != [w,h] or c['at'] != [100,100] or c['xwayland']:
        raise RuntimeError(f'wrong test geometry/backend: {c}')

def main():
    if len(sys.argv) == 1:
        (OUT/'input-log.jsonl').write_text('',encoding='utf-8')
        c=client()
        (OUT/'environment.txt').write_text(
            f'Date: {stamp()}\nHyprland: {run(["hyprctl","version"]).splitlines()[0]}\n'
            f'WAYLAND_DISPLAY={__import__("os").environ.get("WAYLAND_DISPLAY")}\n'
            f'Client PID: {c["pid"]}\nClient class: {c["class"]}\nNative Wayland (xwayland={c["xwayland"]})\n'
            f'Initial client: {json.dumps(c,sort_keys=True)}\n',encoding='utf-8')
        log('review-start',window=c)
    elif sys.argv[1] == 'snapshot': snapshot(sys.argv[2])
    elif sys.argv[1] == 'capture': capture(sys.argv[2])
    elif sys.argv[1] == 'resize': resize(int(sys.argv[2]),int(sys.argv[3]))
    elif sys.argv[1] == 'atspi-click': atspi_click(sys.argv[2])
    elif sys.argv[1] == 'pointer-click': pointer_click_node(sys.argv[2])
    elif sys.argv[1] == 'key': key(sys.argv[2],sys.argv[3] if len(sys.argv)>3 else '')
    elif sys.argv[1] == 'tree': print(json.dumps([row(n) for n in nodes() if name(n)],indent=2,ensure_ascii=False))
    else: raise SystemExit(f'unknown command: {sys.argv[1]}')

if __name__=='__main__': main()
