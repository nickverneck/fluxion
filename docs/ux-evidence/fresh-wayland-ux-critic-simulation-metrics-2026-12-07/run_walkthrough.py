#!/usr/bin/env python3
"""Run the non-mutating task-based current-head Workbench review."""
from __future__ import annotations
import importlib.util, json, os, subprocess, sys, time
from pathlib import Path
ROOT=Path('/home/nick/dev/fluxion')
OUT=ROOT/'docs/ux-evidence/fresh-wayland-ux-critic-simulation-metrics-2026-12-07'
DRIVER_PATH=OUT/'critic_driver.py'
spec=importlib.util.spec_from_file_location('critic_driver',DRIVER_PATH)
d=importlib.util.module_from_spec(spec); sys.modules['critic_driver']=d; spec.loader.exec_module(d)
CLASS='com.electrocad.workbench'
def sysrun(args,check=True):
    return subprocess.run(args,check=check,text=True,capture_output=True).stdout.strip()
def atspi_status(value):
    return sysrun(['gdbus','call','--session','--dest','org.a11y.Bus','--object-path','/org/a11y/bus','--method','org.freedesktop.DBus.Properties.Set','org.a11y.Status','IsEnabled',f'<{str(value).lower()}>'])
def install_rule(w,h):
    d.hypr(f'''if ElectroCADUxCriticRule then ElectroCADUxCriticRule:set_enabled(false) end
ElectroCADUxCriticRule = hl.window_rule({{name="electrocad-ux-critic-20261207",match={{class="{CLASS}"}},float=true,size={{{w},{h}}},center=true}})
hl.dispatch(hl.dsp.focus({{workspace="3"}}))''')
def selected_state(expected):
    rows=[d.row(n) for n in d.nodes() if n.get_role_name()=='tree item']
    chosen=[x for x in rows if x['selected']]
    target=next((x for x in chosen if x['name'].startswith(expected+':')),None)
    if len(chosen)!=1 or not target: raise RuntimeError(f'expected only {expected} selected, got {[x["name"] for x in chosen]}')
    panel=any(x['name']==f'Properties for {expected}' for x in (d.row(n) for n in d.nodes()))
    if not panel: raise RuntimeError(f'inspector does not identify {expected}')
    return target

def click_role(role,w,h,capture=False):
    target={'Battery':'Battery: 48 V · 20 Ah','Outbound wire':'Outbound wire: Cu · AWG 12 · 2.00 m','Return wire':'Return wire: Cu · AWG 12 · 2.00 m','Load':'Load: 24.00 Ω resistive'}[role]
    d.click(target)
    row=selected_state(role)
    if capture:
        label=f'selected-{role.lower().replace(" ","-")}-{w}x{h}'
        d.snapshot(label); d.capture(label)
    print(f'ROLE {w}x{h}: {role} selected/focused={row["focused"]}; inspector matches',flush=True)

def library_walk(w,h):
    d.click('Library')
    nodes=d.nodes(); tabs=[d.row(n) for n in nodes if n.get_role_name()=='page tab']
    if not next((x for x in tabs if x['name']=='Library' and x['selected']),None): raise RuntimeError('Library tab not selected')
    label=f'library-start-{w}x{h}'; d.snapshot(label); d.capture(label)
    notes=[x for x in (d.row(n) for n in d.nodes()) if x['role']=='comment' and 'More' in x['name']]
    print(f'LIBRARY {w}x{h}: selected, cue={[x["name"] for x in notes]}',flush=True)
    focus=None
    for i in range(16):
        d.key('tab')
        focus=next((d.row(n) for n in d.nodes() if d.row(n)['focused']),None)
        print(f'LIBRARY TAB {w}x{h} {i+1}: {focus and focus["name"]}',flush=True)
        if focus and focus['name'].startswith('Copy full ID and source references for Aluminum'):
            break
    if not focus or not focus['name'].startswith('Copy full ID and source references for Aluminum'):
        raise RuntimeError(f'Library Tab did not reach lower Aluminum references at {w}x{h}: {focus}')
    label=f'library-lower-focus-{w}x{h}'; d.snapshot(label); d.capture(label)
    return focus

def property_scroll(w,h):
    for i in range(16):
        btn=next((n for n in d.nodes() if d.node_name(n).startswith('Scroll Properties downward') and d.row(n)['enabled']),None)
        if not btn: break
        ok=btn.get_n_actions()>0 and btn.do_action(0)
        if not ok: raise RuntimeError('Properties downward action failed')
        d.log('inspector-scroll-down',size=[w,h],index=i+1)
        time.sleep(.18)
    label=f'properties-lower-{w}x{h}'; d.snapshot(label); d.capture(label)
    names=[d.node_name(n) for n in d.nodes()]
    low='Return wire initial temperature in °C'
    field=next((n for n in d.nodes() if d.node_name(n)==low),None)
    if not field: raise RuntimeError(f'missing Return temperature field at {w}x{h}')
    before=d.row(field); focused=field.grab_focus(); time.sleep(.5)
    current=next((d.row(n) for n in d.nodes() if d.node_name(n)==low),None)
    if not current: raise RuntimeError('focused temperature field disappeared')
    d.log('focus-lower-property',size=[w,h],ok=bool(focused),before=before,after=current)
    label=f'properties-temperature-focused-{w}x{h}'; d.snapshot(label); d.capture(label)
    return current

def viewport_controls(w,h):
    controls=next((n for n in d.nodes() if d.node_name(n)=='Show camera view controls'),None)
    if not controls: raise RuntimeError('camera view controls action absent')
    if not controls.do_action(0): raise RuntimeError('camera controls did not open')
    time.sleep(.3)
    label=f'viewport-controls-{w}x{h}'; d.snapshot(label); d.capture(label)
    focusables=[d.row(n) for n in d.nodes() if d.row(n)['role']=='button' and ('axis' in d.node_name(n).lower() or 'camera' in d.node_name(n).lower())]
    print(f'VIEWPORT {w}x{h}: {[(x["name"],x.get("extents")) for x in focusables]}',flush=True)

original_clients=json.loads((OUT/'clients-before.json').read_text())
original_workspace=json.loads((OUT/'workspace-before.json').read_text())
original_cursor=json.loads((OUT/'cursor-before.json').read_text())
original_a11y=(OUT/'atspi-enabled-before.txt').read_text().strip()
was_enabled='true' in original_a11y.lower()
if any(c.get('class')==CLASS for c in json.loads(sysrun(['hyprctl','clients','-j']))): raise RuntimeError('pre-existing Workbench; preserve it and abort')
binary=ROOT/'prototypes/workbench-ui/target/debug/electrocad-workbench-prototype'
pidfile=OUT/'pid.txt'
log=(OUT/'workbench.log').open('ab')
proc=None
try:
    atspi_status(True)
    env=os.environ.copy(); env.pop('DISPLAY',None); env['XDG_SESSION_TYPE']='wayland'; env.setdefault('WAYLAND_DISPLAY','wayland-1')
    install_rule(1000,700)
    proc=subprocess.Popen([str(binary)],cwd=ROOT,env=env,stdout=log,stderr=subprocess.STDOUT)
    pidfile.write_text(str(proc.pid)+'\n')
    for _ in range(300):
        try: c=d.client(proc.pid)
        except StopIteration: c=None
        if c: break
        if proc.poll() is not None: raise RuntimeError(f'Workbench exited {proc.returncode}; inspect workbench.log')
        time.sleep(.1)
    if not c: raise RuntimeError('Workbench did not map')
    if c['size']!=[1000,700] or c['xwayland']: raise RuntimeError(f'unexpected Wayland client {c}')
    d.snapshot('walkthrough-initial-1000x700'); d.capture('walkthrough-initial-1000x700')
    selected_state('Battery')
    click_role('Outbound wire',1000,700,True)
    click_role('Return wire',1000,700,True)
    click_role('Load',1000,700,True)
    click_role('Battery',1000,700,False)
    library_walk(1000,700)
    d.click('Design')
    click_role('Return wire',1000,700,False)
    temp=property_scroll(1000,700)
    # Resize while a lower inspector control owns focus, then verify state and value are retained.
    d.resize(1256,756)
    focus=next((d.row(n) for n in d.nodes() if d.node_name(n)=='Return wire initial temperature in °C'),None)
    if not focus: raise RuntimeError('lower inspector field disappeared after resize')
    d.snapshot('properties-after-resize-1256x756'); d.capture('properties-after-resize-1256x756')
    d.log('resize-focus-retention',before=temp,after=focus)
    print(f'RESIZE focus retained={focus["focused"]}; bounds={focus.get("extents")}',flush=True)
    click_role('Battery',1256,756,False)
    click_role('Outbound wire',1256,756,False)
    click_role('Return wire',1256,756,True)
    click_role('Load',1256,756,False)
    click_role('Return wire',1256,756,False)
    # The inspector retains the last selected role; return to its upper edge without model edits.
    for i in range(16):
        btn=next((n for n in d.nodes() if d.node_name(n).startswith('Scroll Properties upward') and d.row(n)['enabled']),None)
        if not btn: break
        if not btn.do_action(0): raise RuntimeError('Properties upward action failed')
        time.sleep(.15)
    library_walk(1256,756)
    d.click('Design')
    click_role('Battery',1256,756,False)
    viewport_controls(1256,756)
    # The overlay remains a view-only control; Fit and Reset restore default framing.
    for name in ('Fit scene to viewport','Reset camera to default view'):
        n=next(n for n in d.nodes() if d.node_name(n)==name)
        ok=n.get_n_actions()>0 and n.do_action(0)
        if not ok: raise RuntimeError(f'{name} did not activate')
        time.sleep(.3)
    d.snapshot('viewport-reset-1256x756'); d.capture('viewport-reset-1256x756')
    print('Walkthrough passed; no simulation started and no design fields edited.',flush=True)
finally:
    if proc is not None and proc.poll() is None:
        proc.terminate()
        try: proc.wait(timeout=5)
        except subprocess.TimeoutExpired: proc.kill(); proc.wait(timeout=5)
    log.close()
    try: d.hypr('if ElectroCADUxCriticRule then ElectroCADUxCriticRule:set_enabled(false) end')
    except Exception as e: print(f'rule cleanup warning: {e}',file=sys.stderr)
    try:
        cur=original_cursor
        d.hypr(f"hl.dispatch(hl.dsp.cursor.move({{x={cur['x']},y={cur['y']}}}))")
        ws=str(original_workspace.get('name','1'))
        d.hypr(f'hl.dispatch(hl.dsp.focus({{workspace={json.dumps(ws)}}}))')
        # Re-focus the original client when it still exists on the restored workspace.
        original_focus=next((x for x in original_clients if x.get('focusHistoryID')==0),None)
        if original_focus:
            subprocess.run(['hyprctl','dispatch','focuswindow',f"address:{original_focus['address']}"],check=False,capture_output=True,text=True)
    except Exception as e: print(f'desktop restoration warning: {e}',file=sys.stderr)
    atspi_status(was_enabled)
    (OUT/'workspace-after.json').write_text(sysrun(['hyprctl','activeworkspace','-j'])+'\n')
    (OUT/'cursor-after.json').write_text(sysrun(['hyprctl','cursorpos','-j'])+'\n')
    (OUT/'clients-after.json').write_text(sysrun(['hyprctl','clients','-j'])+'\n')
    (OUT/'atspi-enabled-after.txt').write_text(sysrun(['gdbus','call','--session','--dest','org.a11y.Bus','--object-path','/org/a11y/bus','--method','org.freedesktop.DBus.Properties.Get','org.a11y.Status','IsEnabled'])+'\n')
    (OUT/'screen-reader-after.txt').write_text(sysrun(['gsettings','get','org.gnome.desktop.a11y.applications','screen-reader-enabled'])+'\n')
    (OUT/'toolkit-accessibility-after.txt').write_text(sysrun(['gsettings','get','org.gnome.desktop.interface','toolkit-accessibility'])+'\n')
