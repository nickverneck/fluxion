#!/usr/bin/env python3
"""Native Wayland critique driver; input is logged, fixtures live under /tmp."""
from __future__ import annotations
import datetime, json, os, signal, subprocess, sys, time
from pathlib import Path
import gi

gi.require_version('Atspi', '2.0')
from gi.repository import Atspi

ROOT = Path(__file__).resolve().parent
REPO = Path('/home/nick/dev/fluxion')
BINARY = REPO / 'prototypes/workbench-ui/target/release/electrocad-workbench-prototype'
CLASS = 'com.electrocad.workbench'
PIDFILE = Path('/tmp/electrocad-terminal-editor-action-labels/workbench.pid')
Atspi.init()

def command(args, check=True):
    return subprocess.run(args, check=check, text=True, capture_output=True).stdout.strip()

def hypr(code):
    result = subprocess.run(['hyprctl', 'eval', code], text=True, capture_output=True)
    out = (result.stdout + result.stderr).strip()
    if result.returncode or result.stdout.strip() != 'ok':
        raise RuntimeError(f'Hyprland expression failed: {out}')
    return out

def clients(): return json.loads(command(['hyprctl', '-j', 'clients']))
def client():
    rows = [c for c in clients() if c.get('class') == CLASS]
    if not rows: raise RuntimeError('Workbench compositor client is absent')
    return rows[-1]
def app():
    pid = client()['pid']
    desktop = Atspi.get_desktop(0)
    for i in range(desktop.get_child_count()):
        node = desktop.get_child_at_index(i)
        if node:
            try:
                if node.get_process_id() == pid: return node
            except Exception: pass
    raise RuntimeError(f'Workbench PID {pid} is absent from AT-SPI')
def walk(node):
    yield node
    for i in range(node.get_child_count()):
        child = node.get_child_at_index(i)
        if child: yield from walk(child)
def name(node):
    try: return node.get_name() or ''
    except Exception: return ''
def row(node):
    states=node.get_state_set()
    out={'name':name(node),'role':node.get_role_name()}
    for key, enum in [('focused','FOCUSED'),('enabled','ENABLED'),('showing','SHOWING'),('selected','SELECTED'),('visible','VISIBLE')]:
        try: out[key]=states.contains(getattr(Atspi.StateType,enum))
        except Exception: pass
    try:
        b=Atspi.Component.get_extents(node,Atspi.CoordType.SCREEN)
        out['extents']=[b.x,b.y,b.width,b.height]
    except Exception: pass
    try:
        d=node.get_description()
        if d: out['description']=d
    except Exception: pass
    try:
        n=node.get_n_actions()
        if n: out['actions']=[node.get_action_name(i) for i in range(n)]
    except Exception: pass
    try:
        value=node.get_value_iface()
        if value: out['value']=value.get_current_value()
    except Exception: pass
    try:
        text=node.get_text_iface()
        if text:
            count=text.get_character_count()
            out['text']=text.get_text(0,count)
    except Exception: pass
    return out
def nodes(): return list(walk(app()))
def log(event, **fields):
    entry={'at':datetime.datetime.now().astimezone().isoformat(timespec='milliseconds'),'event':event,**fields}
    with (ROOT/'input-log.jsonl').open('a',encoding='utf-8') as f: f.write(json.dumps(entry,ensure_ascii=False)+'\n')
    print(json.dumps(entry,ensure_ascii=False),flush=True)
def snapshot(label):
    c=client()
    data={'label':label,'captured_at':datetime.datetime.now().astimezone().isoformat(timespec='milliseconds'),'window':c,'nodes':[row(n) for n in nodes() if name(n)]}
    (ROOT/f'{label}.json').write_text(json.dumps(data,indent=2,ensure_ascii=False)+'\n')
    log('snapshot',label=label,node_count=len(data['nodes']),window={'class':c['class'],'size':c['size'],'at':c['at'],'xwayland':c['xwayland']})
    return data
def capture(label):
    c=client();x,y=c['at'];w,h=c['size'];path=ROOT/f'{label}.png'
    subprocess.run(['grim','-g',f'{x},{y} {w}x{h}',str(path)],check=True)
    log('screenshot',label=label,path=path.name,window={'at':c['at'],'size':c['size']})
def find(target, prefix=False):
    for n in nodes():
        value=name(n)
        if (value.startswith(target) if prefix else value==target): return n
    raise RuntimeError(f'AT-SPI node not found: {target!r}')
def click_action(target):
    n=find(target);count=n.get_n_actions();ok=count>0 and n.do_action(0)
    log('atspi-action',target=target,count=count,ok=bool(ok),node=row(n))
    if not ok: raise RuntimeError(f'AT-SPI activation failed: {target}')
    time.sleep(.4)
def send_key(key,mods='',address=None):
    address=address or ('address:'+client()['address'])
    hypr('hl.dispatch(hl.dsp.send_shortcut({window='+json.dumps(address)+',key='+json.dumps(key)+',mods='+json.dumps(mods)+'}))')
    log('compositor-shortcut',key=key,mods=mods,address=address)
    time.sleep(.08)
def type_text(text,address=None):
    mapping={'/':'slash','.':'period','-':'minus','_':'minus',' ':'space',':':'semicolon'}
    log('type-text',text=text,address=address or ('address:'+client()['address']))
    for ch in text:
        if ch in mapping: send_key(mapping[ch], 'SHIFT' if ch=='_' else '', address)
        elif ch.isalpha() and ch.isupper(): send_key(ch.lower(),'SHIFT',address)
        else: send_key(ch,'',address)
def resize(w,h):
    c=client();address='address:'+c['address']
    hypr(f'hl.dispatch(hl.dsp.window.resize({{window={json.dumps(address)},x={w},y={h},relative=false}}))')
    hypr(f'hl.dispatch(hl.dsp.window.move({{window={json.dumps(address)},x=100,y=100,relative=false}}))')
    time.sleep(.9);c=client()
    if c['size'] != [w,h] or c['at'] != [100,100] or c['xwayland']:
        raise RuntimeError(f'unexpected client geometry/backend: {c}')
    log('resize',window={'at':c['at'],'size':c['size'],'xwayland':c['xwayland']})
def pointer_click(local_x,local_y):
    from evdev import UInput,ecodes as e
    c=client();gx=c['at'][0]+local_x;gy=c['at'][1]+local_y
    hypr(f'hl.dispatch(hl.dsp.cursor.move({{x={gx},y={gy}}}))')
    time.sleep(.12)
    log('uinput-pointer-click',local=[local_x,local_y],global_=[gx,gy],window={'at':c['at'],'size':c['size']},device='ElectroCAD terminal editor guard critic (synthetic UInput)',vendor='0x1209',product='0xecad',events=['BTN_LEFT down','SYN_REPORT','BTN_LEFT up','SYN_REPORT'])
    with UInput({e.EV_KEY:[e.BTN_LEFT]},name='ElectroCAD terminal editor guard critic',bustype=e.BUS_USB,vendor=0x1209,product=0xecad) as ui:
        ui.write(e.EV_KEY,e.BTN_LEFT,1);ui.syn();time.sleep(.08)
        ui.write(e.EV_KEY,e.BTN_LEFT,0);ui.syn()
    time.sleep(.5)
def wheel(local_x,local_y,steps):
    from evdev import UInput,ecodes as e
    c=client();gx=c['at'][0]+local_x;gy=c['at'][1]+local_y
    hypr(f'hl.dispatch(hl.dsp.cursor.move({{x={gx},y={gy}}}))')
    time.sleep(.12)
    log('uinput-wheel',local=[local_x,local_y],global_=[gx,gy],steps=steps,device='ElectroCAD terminal editor guard critic (synthetic UInput)',events=['REL_WHEEL']*abs(steps))
    with UInput({e.EV_REL:[e.REL_WHEEL]},name='ElectroCAD terminal editor guard critic wheel',bustype=e.BUS_USB,vendor=0x1209,product=0xecad) as ui:
        for _ in range(abs(steps)):
            ui.write(e.EV_REL,e.REL_WHEEL,-1 if steps>0 else 1);ui.syn();time.sleep(.12)
    time.sleep(.5)
def wait_prefix(prefix,timeout=20):
    until=time.monotonic()+timeout
    while time.monotonic()<until:
        try:
            for n in nodes():
                if name(n).startswith(prefix): return n
        except Exception: pass
        time.sleep(.2)
    raise TimeoutError(f'AT-SPI node did not appear: {prefix!r}')
def launch():
    if any(c.get('class')==CLASS for c in clients()): raise RuntimeError('Pre-existing Workbench; refusing to launch')
    command(['gdbus','call','--session','--dest','org.a11y.Bus','--object-path','/org/a11y/bus','--method','org.freedesktop.DBus.Properties.Set','org.a11y.Status','IsEnabled','<true>'])
    command(['gsettings','set','org.gnome.desktop.interface','toolkit-accessibility','true'])
    hypr('if TerminalEditorGuardRule then TerminalEditorGuardRule:set_enabled(false) end\nTerminalEditorGuardRule = hl.window_rule({name="terminal-editor-guard",match={class="com.electrocad.workbench"},float=true,size={1000,700},center=true})\nhl.dispatch(hl.dsp.focus({workspace="3"}))')
    env=os.environ.copy();env.pop('DISPLAY',None);env['XDG_SESSION_TYPE']='wayland';env.setdefault('WAYLAND_DISPLAY','wayland-1')
    logfile=(ROOT/'workbench.log').open('ab')
    proc=subprocess.Popen([str(BINARY)],cwd=REPO,env=env,stdout=logfile,stderr=subprocess.STDOUT,start_new_session=True)
    PIDFILE.write_text(str(proc.pid)+'\n')
    log('launch',pid=proc.pid,binary=str(BINARY),binary_sha256=command(['sha256sum',str(BINARY)]).split()[0])
    for _ in range(300):
        if any(c.get('class')==CLASS for c in clients()): break
        if proc.poll() is not None: raise RuntimeError(f'Workbench exited code {proc.returncode}')
        time.sleep(.1)
    c=client()
    if c['size'] != [1000,700] or c['xwayland']: raise RuntimeError(f'wrong initial size/backend: {c}')
    capture('launch-1000x700');snapshot('launch-tree-1000x700')
def open_fixture(path):
    names={name(n) for n in nodes()}
    if 'Show project path' in names: click_action('Show project path')
    click_action('ElectroCAD project file path')
    send_key('a','CTRL')
    type_text(str(path))
    send_key('Return')
    marker='Opened '+str(Path(path))
    wait_prefix(marker,timeout=20)
    time.sleep(.5)
    capture('loaded-'+Path(path).stem+'.png');snapshot('loaded-'+Path(path).stem)
    log('fixture-opened',path=str(path),sha256=command(['sha256sum',str(path)]).split()[0],window=client())
def run_hour(label):
    click_action('Run 1 hour')
    wait_prefix('Simulation complete.',timeout=90)
    time.sleep(.5)
    click_action('Show Results view')
    time.sleep(.5)
    capture(label+'-results-before');snapshot(label+'-results-before')
    click_action('Show Viewport view')
    time.sleep(.5)
    capture(label+'-design-before.png');snapshot(label+'-design-before')
def cleanup():
    pid=int(PIDFILE.read_text()) if PIDFILE.exists() else None
    if pid:
        try: os.kill(pid,signal.SIGTERM)
        except ProcessLookupError: pass
        for _ in range(60):
            if not any(c.get('pid')==pid for c in clients()): break
            time.sleep(.1)
        if any(c.get('pid')==pid for c in clients()): os.kill(pid,signal.SIGKILL)
    state=json.loads((ROOT/'environment-before.json').read_text())
    try: hypr('if TerminalEditorGuardRule then TerminalEditorGuardRule:set_enabled(false) end')
    except Exception as exc: log('cleanup-warning',message=f'window-rule cleanup: {exc}')
    try:
        prev=state['active_workspace'].get('name')
        if prev: hypr(f'hl.dispatch(hl.dsp.focus({{workspace={json.dumps(str(prev))}}}))')
    except Exception as exc: log('cleanup-warning',message=f'workspace restore: {exc}')
    cur=state['cursor']
    try: hypr(f"hl.dispatch(hl.dsp.cursor.move({{x={cur['x']},y={cur['y']}}}))")
    except Exception as exc: log('cleanup-warning',message=f'cursor restore: {exc}')
    desired=state['a11y_status']
    enabled='<true>' if 'true' in desired.lower() else '<false>'
    command(['gdbus','call','--session','--dest','org.a11y.Bus','--object-path','/org/a11y/bus','--method','org.freedesktop.DBus.Properties.Set','org.a11y.Status','IsEnabled',enabled])
    command(['gsettings','set','org.gnome.desktop.interface','toolkit-accessibility',state['toolkit_accessibility']])
    command(['gsettings','set','org.gnome.desktop.a11y.applications','screen-reader-enabled',state['screen_reader']])
    after_clients=[]
    for c in clients(): after_clients.append({k:c.get(k) for k in ['class','initialClass','at','size','workspace','floating','xwayland','pid','visible']})
    after={
      'captured_at':datetime.datetime.now().astimezone().isoformat(timespec='milliseconds'),
      'clients':after_clients,
      'active_workspace':json.loads(command(['hyprctl','-j','activeworkspace'])),
      'cursor':json.loads(command(['hyprctl','-j','cursorpos'])),
      'a11y_status':command(['gdbus','call','--session','--dest','org.a11y.Bus','--object-path','/org/a11y/bus','--method','org.freedesktop.DBus.Properties.Get','org.a11y.Status','IsEnabled']),
      'toolkit_accessibility':command(['gsettings','get','org.gnome.desktop.interface','toolkit-accessibility']),
      'screen_reader':command(['gsettings','get','org.gnome.desktop.a11y.applications','screen-reader-enabled']),
      'remaining_workbench_clients':[c for c in after_clients if c.get('class')==CLASS],
      'remaining_portal_clients':[c for c in after_clients if c.get('class') and ('portal' in c['class'].lower() or 'filechooser' in c['class'].lower())],
    }
    (ROOT/'environment-after.json').write_text(json.dumps(after,indent=2,ensure_ascii=False)+'\n')
    log('cleanup-complete',state=after)

def main():
    op=sys.argv[1]
    if op=='launch': launch()
    elif op=='open': open_fixture(sys.argv[2])
    elif op=='resize': resize(int(sys.argv[2]),int(sys.argv[3]))
    elif op=='run': run_hour(sys.argv[2])
    elif op=='snapshot': snapshot(sys.argv[2])
    elif op=='capture': capture(sys.argv[2])
    elif op=='click': click_action(sys.argv[2])
    elif op=='type':
        click_action(sys.argv[2]);send_key('a','CTRL');type_text(sys.argv[3]);snapshot(sys.argv[4]);capture(sys.argv[4])
    elif op=='pointer': pointer_click(int(sys.argv[2]),int(sys.argv[3]))
    elif op=='wheel': wheel(int(sys.argv[2]),int(sys.argv[3]),int(sys.argv[4]))
    elif op=='key': send_key(sys.argv[2],sys.argv[3] if len(sys.argv)>3 else '')
    elif op=='tree': print(json.dumps([row(n) for n in nodes() if name(n)],indent=2,ensure_ascii=False))
    elif op=='cleanup': cleanup()
    else: raise SystemExit('launch|open PATH|resize W H|run LABEL|snapshot LABEL|capture LABEL|click NAME|type ENTRY VALUE LABEL|pointer X Y|wheel X Y STEPS|key KEY [MODS]|tree|cleanup')
if __name__=='__main__': main()
