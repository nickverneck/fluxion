#!/usr/bin/env python3
"""Exercise project-picker cancellation and simulation cancel on the requested binary."""
from __future__ import annotations
import importlib.util, json, os, subprocess, sys, time
from pathlib import Path
ROOT=Path(__file__).resolve().parent
REPO=Path('/home/nick/dev/fluxion')
spec=importlib.util.spec_from_file_location('round57_driver',ROOT/'critic_driver.py')
d=importlib.util.module_from_spec(spec);sys.modules['round57_driver']=d;spec.loader.exec_module(d)
CLASS='com.electrocad.workbench'
def command(args): return subprocess.run(args,check=True,text=True,capture_output=True).stdout.strip()
def a11y(enabled): command(['gdbus','call','--session','--dest','org.a11y.Bus','--object-path','/org/a11y/bus','--method','org.freedesktop.DBus.Properties.Set','org.a11y.Status','IsEnabled',f'<{str(enabled).lower()}>'])
def log(label,**fields):
    row={'label':label,'at':time.time(),**fields}
    with (ROOT/'project-cancel-input-log.jsonl').open('a',encoding='utf-8') as f:f.write(json.dumps(row,ensure_ascii=False)+'\n')
    print(json.dumps(row,ensure_ascii=False),flush=True)
def role_rows(): return [d.row(n) for n in d.nodes() if d.node_name(n)]
def save(label): d.snapshot(label);d.capture(label)
def click(name): d.click(name)
def send_to(address,key):
    code='hl.dispatch(hl.dsp.send_shortcut({window='+json.dumps('address:'+address)+',key='+json.dumps(key)+',mods=""}))'
    d.hypr(code);time.sleep(.25)
def pointer_click(x,y,address):
    from evdev import UInput, ecodes as e
    d.hypr(f'hl.dispatch(hl.dsp.cursor.move({{x={x},y={y}}}))')
    time.sleep(.08)
    with UInput({e.EV_KEY:[e.BTN_LEFT]},name='electrocad-round57-synthetic-pointer',bustype=e.BUS_USB,vendor=0x1209,product=0xecad) as ui:
        ui.write(e.EV_KEY,e.BTN_LEFT,1);ui.syn();time.sleep(.08)
        ui.write(e.EV_KEY,e.BTN_LEFT,0);ui.syn()
    time.sleep(.4)
def global_clients(): return json.loads(command(['hyprctl','-j','clients']))
def screenshot_full(label):
    p=ROOT/(label+'.png');subprocess.run(['grim',str(p)],check=True);log('fullscreen-screenshot',path=p.name)
def root_windows():
    desk=d.Atspi.get_desktop(0);out=[]
    for i in range(desk.get_child_count()):
        n=desk.get_child_at_index(i)
        if n:
            try: out.append({'pid':n.get_process_id(),'name':d.node_name(n),'role':n.get_role_name(),'children':n.get_child_count()})
            except Exception: pass
    return out
def wait_text(prefix,timeout=5):
    deadline=time.time()+timeout
    while time.time()<deadline:
        rows=role_rows()
        found=[r for r in rows if r['name'].startswith(prefix)]
        if found:return found
        time.sleep(.15)
    return [r for r in role_rows() if r['name'].startswith(prefix)]
def cancel_picker(label):
    time.sleep(1.0)
    clients=global_clients();workbench=next(c for c in clients if c.get('class')==CLASS)
    dialog=next((c for c in clients if c.get('class')=='xdg-desktop-portal-gtk'),None)
    screenshot_full(label+'-picker-open-fullscreen')
    roots=root_windows()
    tree={'clients':clients,'atspi_roots':roots,'dialog_nodes':[]}
    if dialog:
        desk=d.Atspi.get_desktop(0)
        root_node=next((desk.get_child_at_index(i) for i in range(desk.get_child_count()) if desk.get_child_at_index(i) and desk.get_child_at_index(i).get_process_id()==dialog['pid']),None)
        if root_node:
            stack=[root_node]
            while stack:
                node=stack.pop()
                try:
                    name=d.node_name(node);role=node.get_role_name()
                    actions=[]
                    for i in range(node.get_n_actions()):actions.append(node.get_action_name(i))
                    item={'name':name,'role':role,'actions':actions}
                    if name:tree['dialog_nodes'].append(item)
                    if role=='push button' and name.lower() in ('cancel','close') and actions:
                        tree['cancel_node']=item
                        tree['cancel_ok']=bool(node.do_action(0))
                        break
                    for i in range(node.get_child_count()):
                        child=node.get_child_at_index(i)
                        if child:stack.append(child)
                except Exception:continue
    (ROOT/(label+'-picker-open.json')).write_text(json.dumps(tree,indent=2,ensure_ascii=False)+'\n')
    log(label+'-picker-open',clients=clients,atspi_roots=roots,dialog_nodes=tree['dialog_nodes'],cancel_ok=tree.get('cancel_ok'))
    if not tree.get('cancel_ok') and dialog:
        # The portal's Cancel button is at the upper-left of its window. This is
        # compositor-injected pointer input, not a physical mouse action.
        pointer_click(dialog['at'][0]+67,dialog['at'][1]+23,dialog['address'])
        tree['cancel_input']='Hyprland compositor-injected pointer to portal Cancel'
    deadline=time.time()+6
    while time.time()<deadline:
        if not any(c.get('class')=='xdg-desktop-portal-gtk' for c in global_clients()):break
        time.sleep(.2)
    if any(c.get('class')=='xdg-desktop-portal-gtk' for c in global_clients()):
        raise RuntimeError(label+' portal picker did not close after the synthetic Cancel click')
    time.sleep(.6)
    screenshot_full(label+'-after-cancel-fullscreen')
    rows=role_rows()
    (ROOT/(label+'-after-cancel-nodes.json')).write_text(json.dumps(rows,indent=2,ensure_ascii=False)+'\n')
    log(label+'-after-cancel',clients=global_clients(),status=[r for r in rows if 'canceled' in r['name'].lower() or 'preserved' in r['name'].lower() or 'unchanged' in r['name'].lower()])
    return rows

def main():
    baseline=json.loads((ROOT/'clients-before.json').read_text())
    workspace=json.loads((ROOT/'workspace-before.json').read_text())
    cursor=json.loads((ROOT/'cursor-before.json').read_text())
    prior=(ROOT/'atspi-enabled-before.txt').read_text().lower();prior_enabled='true' in prior
    if any(c.get('class')==CLASS for c in global_clients()):raise RuntimeError('preexisting Workbench; abort')
    binary=REPO/'target/workbench-ui/debug/electrocad-workbench-prototype'
    log_file=(ROOT/'project-cancel-workbench.log').open('ab');proc=None
    try:
        a11y(True)
        env=os.environ.copy();env.pop('DISPLAY',None);env['XDG_SESSION_TYPE']='wayland';env.setdefault('WAYLAND_DISPLAY','wayland-1')
        d.hypr('if ElectroCADRound57Rule then ElectroCADRound57Rule:set_enabled(false) end\nElectroCADRound57Rule = hl.window_rule({name="electrocad-round57",match={class="com.electrocad.workbench"},float=true,size={1000,700},center=true})\nhl.dispatch(hl.dsp.focus({workspace="3"}))')
        proc=subprocess.Popen([str(binary)],cwd=REPO,env=env,stdout=log_file,stderr=subprocess.STDOUT)
        (ROOT/'project-cancel-pid.txt').write_text(str(proc.pid)+'\n')
        for _ in range(300):
            try:w=d.client()
            except Exception:w=None
            if w:break
            if proc.poll() is not None:raise RuntimeError(f'Workbench exited {proc.returncode}')
            time.sleep(.1)
        if not w or w['size']!=[1000,700] or w['xwayland']:raise RuntimeError(f'wrong Wayland client: {w}')
        save('project-cancel-initial-1000x700')
        before={'title':w['title'],'hierarchy':[r['name'] for r in role_rows() if r['role']=='tree item']}
        (ROOT/'project-cancel-design-before.json').write_text(json.dumps(before,indent=2)+'\n')

        click('Open project')
        open_rows=cancel_picker('open-project')
        open_status=[r for r in open_rows if 'open canceled' in r['name'].lower()]
        if not open_status:raise RuntimeError('Open picker cancellation status was not exposed')
        after_open={'title':d.client()['title'],'hierarchy':[r['name'] for r in open_rows if r['role']=='tree item'],'status':open_status}
        (ROOT/'project-cancel-open-after.json').write_text(json.dumps(after_open,indent=2,ensure_ascii=False)+'\n')
        log('open-project-state-check',before=before,after=after_open,unchanged=(before['title']==after_open['title'] and before['hierarchy']==after_open['hierarchy']))

        click('Save project as')
        save_rows=cancel_picker('save-as')
        save_status=[r for r in save_rows if 'save as canceled' in r['name'].lower()]
        if not save_status:raise RuntimeError('Save As picker cancellation status was not exposed')
        after_save_as={'title':d.client()['title'],'hierarchy':[r['name'] for r in save_rows if r['role']=='tree item'],'status':save_status}
        (ROOT/'project-cancel-save-as-after.json').write_text(json.dumps(after_save_as,indent=2,ensure_ascii=False)+'\n')
        log('save-as-state-check',before=before,after=after_save_as,unchanged=(before['title']==after_save_as['title'] and before['hierarchy']==after_save_as['hierarchy']))

        # Default target is 3600 s. Cancel quickly while the one-hour worker is active.
        click('Run Until')
        time.sleep(.18)
        active_rows=role_rows()
        active=[r for r in active_rows if any(k in r['name'].lower() for k in ('running','started','paused'))]
        cancel=next((r for r in active_rows if r['name']=='Cancel simulation' and r['enabled']),None)
        if cancel is None:
            # Older label variants include a status suffix; choose the enabled action.
            cancel=next((r for r in active_rows if r['name'].lower().startswith('cancel') and r['enabled']),None)
        if not cancel:raise RuntimeError('simulation Cancel action was not available while Run Until active')
        (ROOT/'simulation-cancel-active-1000x700.json').write_text(json.dumps({'status':active,'cancel':cancel,'window':d.client()},indent=2,ensure_ascii=False)+'\n')
        d.capture('simulation-cancel-active-1000x700');log('simulation-active-before-cancel',status=active,cancel=cancel)
        click(cancel['name'])
        time.sleep(1.0)
        canceled=wait_text('Canceled at',timeout=6)
        save('simulation-cancel-complete-1000x700')
        log('simulation-cancel-result',canceled=canceled,summary=[r for r in role_rows() if r['name'].startswith(('Simulation canceled','Canceled at','Complete ·'))])
    finally:
        if proc is not None and proc.poll() is None:
            proc.terminate()
            try:proc.wait(timeout=5)
            except subprocess.TimeoutExpired:proc.kill();proc.wait(timeout=5)
        log_file.close()
        try:d.hypr('if ElectroCADRound57Rule then ElectroCADRound57Rule:set_enabled(false) end')
        except Exception as exc:print('window rule cleanup warning:',exc,file=sys.stderr)
        try:
            d.hypr(f"hl.dispatch(hl.dsp.cursor.move({{x={cursor['x']},y={cursor['y']}}}))")
            d.hypr(f"hl.dispatch(hl.dsp.focus({{workspace={json.dumps(str(workspace.get('name','4')))}}}))")
            focus=next((c for c in baseline if c.get('focusHistoryID')==0),None)
            if focus:subprocess.run(['hyprctl','dispatch','focuswindow',f"address:{focus['address']}"],check=False,capture_output=True,text=True)
        except Exception as exc:print('desktop restoration warning:',exc,file=sys.stderr)
        a11y(prior_enabled)
        for name,cmd in [('clients-after-cancel.json',['hyprctl','-j','clients']),('workspace-after-cancel.json',['hyprctl','-j','activeworkspace']),('cursor-after-cancel.json',['hyprctl','-j','cursorpos']),('monitors-after-cancel.json',['hyprctl','-j','monitors'])]:
            (ROOT/name).write_text(command(cmd)+'\n')
        (ROOT/'atspi-enabled-after-cancel.txt').write_text(command(['gdbus','call','--session','--dest','org.a11y.Bus','--object-path','/org/a11y/bus','--method','org.freedesktop.DBus.Properties.Get','org.a11y.Status','IsEnabled'])+'\n')
        (ROOT/'screen-reader-after-cancel.txt').write_text(command(['gsettings','get','org.gnome.desktop.a11y.applications','screen-reader-enabled'])+'\n')
        (ROOT/'toolkit-accessibility-after-cancel.txt').write_text(command(['gsettings','get','org.gnome.desktop.interface','toolkit-accessibility'])+'\n')
if __name__=='__main__':main()
