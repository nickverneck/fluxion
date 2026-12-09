#!/usr/bin/env python3
"""Read-only native Wayland walkthrough driver for terminal marker picking."""
from __future__ import annotations
import datetime, json, os, signal, subprocess, sys, time
from pathlib import Path
import gi

gi.require_version('Atspi', '2.0')
from gi.repository import Atspi

ROOT = Path(__file__).resolve().parent
REPO = Path('/home/nick/dev/fluxion')
BINARY = REPO / 'prototypes/workbench-ui/target/release/electrocad-workbench-prototype'
FIXTURE = Path(os.environ.get('ELECTROCAD_CRITIC_FIXTURE', '/home/nick/dev/fluxion/docs/ux-evidence/magnetic-probe-marker-clearance/native-overlap-fixture-v5.json'))
CLASS = 'com.electrocad.workbench'
PIDFILE = Path('/tmp/electrocad-probe-marker-overlap/workbench.pid')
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
            if count: out['text']=text.get_text(0,count)
    except Exception: pass
    return out
def nodes(): return list(walk(app()))
def snapshot(label):
    data={'label':label,'captured_at':datetime.datetime.now().astimezone().isoformat(timespec='milliseconds'),'window':client(),'nodes':[row(n) for n in nodes() if name(n)]}
    (ROOT/f'{label}.json').write_text(json.dumps(data,indent=2,ensure_ascii=False)+'\n')
    log('snapshot',label=label,node_count=len(data['nodes']),window=data['window'])
    return data

def log(event, **fields):
    entry={'at':datetime.datetime.now().astimezone().isoformat(timespec='milliseconds'),'event':event,**fields}
    with (ROOT/'input-log.jsonl').open('a',encoding='utf-8') as f: f.write(json.dumps(entry,ensure_ascii=False)+'\n')
    print(json.dumps(entry,ensure_ascii=False),flush=True)
def capture(label):
    c=client();x,y=c['at'];w,h=c['size'];path=ROOT/f'{label}.png'
    subprocess.run(['grim','-g',f'{x},{y} {w}x{h}',str(path)],check=True)
    log('screenshot',label=label,path=path.name,window=c)
def find(target, prefix=False):
    for n in nodes():
        value=name(n)
        if value.startswith(target) if prefix else value==target: return n
    raise RuntimeError(f'AT-SPI node not found: {target!r}')
def click_action(target):
    n=find(target);count=n.get_n_actions();ok=count>0 and n.do_action(0)
    log('atspi-action',target=target,count=count,ok=bool(ok),node=row(n))
    if not ok:raise RuntimeError(f'AT-SPI activation failed: {target}')
    time.sleep(.4)
def send_key(key,mods='',address=None):
    address=address or ('address:'+client()['address'])
    hypr('hl.dispatch(hl.dsp.send_shortcut({window='+json.dumps(address)+',key='+json.dumps(key)+',mods='+json.dumps(mods)+'}))')
    time.sleep(.12)
def type_text(text,address=None):
    mapping={'/':'slash','.':'period','-':'minus','_':'minus',' ':'space',':':'semicolon'}
    for ch in text:
        if ch in mapping: send_key(mapping[ch], 'SHIFT' if ch=='_' else '', address)
        elif ch.isalpha() and ch.isupper(): send_key(ch.lower(),'SHIFT',address)
        else: send_key(ch,'',address)
def resize(w,h):
    c=client();address='address:'+c['address']
    hypr(f'hl.dispatch(hl.dsp.window.resize({{window={json.dumps(address)},x={w},y={h},relative=false}}))')
    hypr(f'hl.dispatch(hl.dsp.window.move({{window={json.dumps(address)},x=100,y=100,relative=false}}))')
    time.sleep(.8);c=client()
    if c['size'] != [w,h] or c['at'] != [100,100] or c['xwayland']:
        raise RuntimeError(f'unexpected client geometry/backend: {c}')
    log('resize',window=c)
def pointer_click(local_x,local_y):
    from evdev import UInput,ecodes as e
    c=client();gx=c['at'][0]+local_x;gy=c['at'][1]+local_y
    hypr(f'hl.dispatch(hl.dsp.cursor.move({{x={gx},y={gy}}}))')
    time.sleep(.08)
    with UInput({e.EV_KEY:[e.BTN_LEFT]},name='ElectroCAD terminal marker critic',bustype=e.BUS_USB,vendor=0x1209,product=0xecad) as ui:
        ui.write(e.EV_KEY,e.BTN_LEFT,1);ui.syn();time.sleep(.08)
        ui.write(e.EV_KEY,e.BTN_LEFT,0);ui.syn()
    time.sleep(.5)
    log('pointer-click',local=[local_x,local_y],global_=[gx,gy],window=client())
def pointer_middle_drag(start_x,start_y,end_x,end_y):
    from evdev import UInput,ecodes as e
    c=client();gx0=c['at'][0]+start_x;gy0=c['at'][1]+start_y
    gx1=c['at'][0]+end_x;gy1=c['at'][1]+end_y
    hypr(f'hl.dispatch(hl.dsp.cursor.move({{x={gx0},y={gy0}}}))')
    time.sleep(.12)
    with UInput({e.EV_KEY:[e.BTN_MIDDLE]},name='ElectroCAD probe placement pan',bustype=e.BUS_USB,vendor=0x1209,product=0xecad) as ui:
        ui.write(e.EV_KEY,e.BTN_MIDDLE,1);ui.syn();time.sleep(.08)
        hypr(f'hl.dispatch(hl.dsp.cursor.move({{x={gx1},y={gy1}}}))')
        time.sleep(.12)
        ui.write(e.EV_KEY,e.BTN_MIDDLE,0);ui.syn()
    time.sleep(.5)
    log('middle-pan',start_local=[start_x,start_y],end_local=[end_x,end_y],start_global=[gx0,gy0],end_global=[gx1,gy1],window=client())
def launch():
    if any(c.get('class')==CLASS for c in clients()):raise RuntimeError('Pre-existing Workbench; refusing to launch')
    state=json.loads((ROOT/'environment-before.json').read_text())
    # Keep toolkit/accessibility state reversible, and leave screen-reader setting untouched.
    command(['gdbus','call','--session','--dest','org.a11y.Bus','--object-path','/org/a11y/bus','--method','org.freedesktop.DBus.Properties.Set','org.a11y.Status','IsEnabled','<true>'])
    command(['gsettings','set','org.gnome.desktop.interface','toolkit-accessibility','true'])
    hypr('if TerminalMarkerCriticRule then TerminalMarkerCriticRule:set_enabled(false) end\nTerminalMarkerCriticRule = hl.window_rule({name="terminal-marker-critic",match={class="com.electrocad.workbench"},float=true,size={1000,700},center=true})\nhl.dispatch(hl.dsp.focus({workspace="3"}))')
    env=os.environ.copy();env.pop('DISPLAY',None);env['XDG_SESSION_TYPE']='wayland'
    env.setdefault('WAYLAND_DISPLAY','wayland-1')
    log_file=(ROOT/'workbench.log').open('wb')
    proc=subprocess.Popen([str(BINARY)],cwd=REPO,env=env,stdout=log_file,stderr=subprocess.STDOUT,start_new_session=True)
    PIDFILE.write_text(str(proc.pid)+'\n')
    log('launch',pid=proc.pid,binary=str(BINARY),fixture=str(FIXTURE))
    for _ in range(300):
        if any(c.get('class')==CLASS for c in clients()):break
        if proc.poll() is not None:raise RuntimeError(f'Workbench exited code {proc.returncode}')
        time.sleep(.1)
    c=client()
    if c['size'] != [1000,700] or c['xwayland']:raise RuntimeError(f'wrong initial size/backend: {c}')
    capture('initial-1000x700');snapshot('initial-tree-1000x700')
def portal_open_fixture():
    click_action('Open project');time.sleep(1)
    rows=clients()
    portal=next((c for c in rows if 'portal' in c.get('class','').lower() or 'file' in c.get('class','').lower()),None)
    log('portal-after-open',clients=rows,portal=portal)
    (ROOT/'portal-tree.json').write_text(json.dumps([row(n) for n in nodes()],indent=2,ensure_ascii=False)+'\n')
    capture('open-picker-fullscreen')
    if not portal: raise RuntimeError('No native portal/file picker window appeared')
    address='address:'+portal['address']
    # GTK file chooser location entry is available via Ctrl+L.
    hypr('hl.dispatch(hl.dsp.send_shortcut({window='+json.dumps(address)+',key="l",mods="CTRL"}))')
    time.sleep(.25)
    type_text(str(FIXTURE),address)
    time.sleep(.2)
    gx=portal['at'][0]+portal['size'][0]-74
    gy=portal['at'][1]+23
    from evdev import UInput,ecodes as e
    hypr(f'hl.dispatch(hl.dsp.cursor.move({{x={gx},y={gy}}}))')
    time.sleep(.08)
    with UInput({e.EV_KEY:[e.BTN_LEFT]},name='ElectroCAD portal open',bustype=e.BUS_USB,vendor=0x1209,product=0xecad) as ui:
        ui.write(e.EV_KEY,e.BTN_LEFT,1);ui.syn();time.sleep(.08)
        ui.write(e.EV_KEY,e.BTN_LEFT,0);ui.syn()
    time.sleep(1.5)
    log('project-open-complete',client=client(),portal_open=any('xdg-desktop-portal' in c.get('class','') for c in clients()),portal_open_point=[gx,gy])
    capture('project-loaded-1000x700');snapshot('project-tree-1000x700')
def main():
    op=sys.argv[1]
    if op=='launch':launch()
    elif op=='open':portal_open_fixture()
    elif op=='snapshot':snapshot(sys.argv[2])
    elif op=='capture':capture(sys.argv[2])
    elif op=='resize':resize(int(sys.argv[2]),int(sys.argv[3]))
    elif op=='click':click_action(sys.argv[2])
    elif op=='pointer':pointer_click(int(sys.argv[2]),int(sys.argv[3]))
    elif op=='pan':pointer_middle_drag(*map(int,sys.argv[2:6]))
    elif op=='tree':print(json.dumps([row(n) for n in nodes() if name(n)],indent=2,ensure_ascii=False))
    elif op=='cleanup':cleanup()
    else:raise SystemExit('launch|open|snapshot LABEL|capture LABEL|resize W H|click NAME|pointer X Y|pan X0 Y0 X1 Y1|tree|cleanup')
def cleanup():
    pid=int(PIDFILE.read_text()) if PIDFILE.exists() else None
    if pid:
        try:os.kill(pid,signal.SIGTERM)
        except ProcessLookupError:pass
        for _ in range(50):
            if not any(c.get('pid')==pid for c in clients()):break
            time.sleep(.1)
    state=json.loads((ROOT/'environment-before.json').read_text())
    # Disable temporary window rule and restore desktop state.
    try:hypr('if TerminalMarkerCriticRule then TerminalMarkerCriticRule:set_enabled(false) end')
    except Exception as exc:log('cleanup-warning',message=str(exc))
    try:
        prev=state['active_workspace'].get('name')
        if prev:hypr(f'hl.dispatch(hl.dsp.focus({{workspace={json.dumps(str(prev))}}}))')
    except Exception as exc:log('cleanup-warning',message=str(exc))
    cur=state['cursor']
    try:hypr(f"hl.dispatch(hl.dsp.cursor.move({{x={cur['x']},y={cur['y']}}}))")
    except Exception as exc:log('cleanup-warning',message=str(exc))
    command(['gdbus','call','--session','--dest','org.a11y.Bus','--object-path','/org/a11y/bus','--method','org.freedesktop.DBus.Properties.Set','org.a11y.Status','IsEnabled','<true>' if '<true>' in state['a11y_status'] else '<false>'])
    # gsettings values from exact recorded values.
    command(['gsettings','set','org.gnome.desktop.interface','toolkit-accessibility',state['toolkit_accessibility']])
    command(['gsettings','set','org.gnome.desktop.a11y.applications','screen-reader-enabled',state['screen_reader']])
    after={
      'clients':clients(),'active_workspace':json.loads(command(['hyprctl','-j','activeworkspace'])),
      'cursor':json.loads(command(['hyprctl','-j','cursorpos'])),
      'a11y_status':command(['gdbus','call','--session','--dest','org.a11y.Bus','--object-path','/org/a11y/bus','--method','org.freedesktop.DBus.Properties.Get','org.a11y.Status','IsEnabled']),
      'toolkit_accessibility':command(['gsettings','get','org.gnome.desktop.interface','toolkit-accessibility']),
      'screen_reader':command(['gsettings','get','org.gnome.desktop.a11y.applications','screen-reader-enabled'])}
    (ROOT/'environment-after.json').write_text(json.dumps(after,indent=2)+'\n')
    log('cleanup-complete',state=after)
if __name__=='__main__':main()
