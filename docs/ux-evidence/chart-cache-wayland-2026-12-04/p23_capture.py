#!/usr/bin/python3
import json, subprocess, time, threading
from pathlib import Path
import gi
gi.require_version('Atspi','2.0')
from gi.repository import Atspi, GLib
ROOT=Path('/home/nick/dev/fluxion/docs/ux-evidence/chart-cache-wayland-2026-12-04')
WINDOW='address:0x55a37f549440'; APP='electrocad-workbench-prototype'
def mono(): return time.monotonic_ns()
def log(x): print(json.dumps(x,ensure_ascii=False),flush=True)
def walk(n):
    yield n
    for i in range(n.get_child_count()):
        c=n.get_child_at_index(i)
        if c: yield from walk(c)
def appnode():
    d=Atspi.get_desktop(0)
    for i in range(d.get_child_count()):
        a=d.get_child_at_index(i)
        if a and a.get_name()==APP: return a
    raise RuntimeError('application missing')
def nodes(): return list(walk(appnode()))
def labels():
    out=[]
    for n in nodes():
        name=n.get_name() or ''
        if not name: continue
        row={'name':name,'role':n.get_role_name(),'focused':n.get_state_set().contains(Atspi.StateType.FOCUSED),'showing':n.get_state_set().contains(Atspi.StateType.SHOWING),'selected':n.get_state_set().contains(Atspi.StateType.SELECTED)}
        try:
            if n.get_role_name()=='entry': row['value']=Atspi.Text.get_text(n,0,-1)
        except Exception: pass
        try:
            desc=n.get_description()
            if desc: row['description']=desc
        except Exception: pass
        out.append(row)
    return out
def find(name):
    for n in nodes():
        if n.get_name()==name: return n
    raise RuntimeError('missing '+name)
def set_enabled(enabled):
    subprocess.run(['gdbus','call','--session','--dest','org.a11y.Bus','--object-path','/org/a11y/bus','--method','org.freedesktop.DBus.Properties.Set','org.a11y.Status','IsEnabled',f'<{str(enabled).lower()}>'],check=True,stdout=subprocess.DEVNULL)
def screenshot(label,w,h):
    path=ROOT/(label+'.png')
    subprocess.run(['grim','-g',f'100,100 {w}x{h}',str(path)],check=True)
    state=[x for x in labels() if 'Wire temp chart' in x['name'] or '25.007' in x['name'] or '25.023' in x['name'] or '25.015' in x['name'] or 'Outbound · Cu AWG12' in x['name'] or 'Return · Cu AWG12' in x['name'] or ('range' in x.get('description','').lower())]
    log({'action':'capture','label':label,'window_size':next(x['size'] for x in json.loads(subprocess.check_output(['hyprctl','clients','-j'],text=True)) if x['address']==WINDOW.replace('address:','')),'accessible_state':state,'screenshot':str(path),'at_ns':mono()})
def main():
    Atspi.init(); listener=Atspi.EventListener.new(lambda e,d=None:None,None); listener.register('object:state-changed:focused')
    set_enabled(True); loop=GLib.MainLoop(); threading.Thread(target=loop.run,daemon=True).start();time.sleep(.5)
    log({'action':'capture-session-start','at_ns':mono(),'labels':labels()})
    # Expand chart details, preserving the current run and unsaved design state.
    buttons=[n for n in nodes() if (n.get_name() or '').startswith('Show exact data details for Wire temp chart')]
    if buttons:
        b=buttons[0]; actions=b.get_n_actions(); result=actions>0 and b.do_action(0)
        log({'action':'expand-wire-chart-details','button':b.get_name(),'action_count':actions,'result':bool(result),'at_ns':mono()})
        time.sleep(.7)
    screenshot('chart-12ohm-details-1256x756',1256,756)
    details=[]
    for x in labels():
        if any(k in x['name'] for k in ['Wire temp','Outbound','Return','25.007','25.015','25.023','Displayed Y axis range','°C']): details.append(x)
    log({'action':'expanded-accessibility-details-1256x756','items':details,'at_ns':mono()})
    cmd='hl.dispatch(hl.dsp.window.resize({window="'+WINDOW+'",x=1000,y=700,relative=false}))'
    output=subprocess.check_output(['hyprctl','eval',cmd],text=True).strip();time.sleep(1.2)
    log({'action':'resize','hyprctl':output,'window':next(x for x in json.loads(subprocess.check_output(['hyprctl','clients','-j'],text=True)) if x['address']==WINDOW.replace('address:','')),'at_ns':mono()})
    screenshot('chart-12ohm-details-1000x700',1000,700)
    details=[]
    for x in labels():
        if any(k in x['name'] for k in ['Wire temp','Outbound','Return','25.007','25.015','25.023','Displayed Y axis range','°C']): details.append(x)
    log({'action':'expanded-accessibility-details-1000x700','items':details,'at_ns':mono()})
    set_enabled(False);listener.deregister('object:state-changed:focused');loop.quit()
    log({'action':'capture-session-end','at_ns':mono(),'workspace':subprocess.check_output(['hyprctl','activeworkspace','-j'],text=True).strip(),'atspi_enabled':subprocess.check_output(['gdbus','call','--session','--dest','org.a11y.Bus','--object-path','/org/a11y/bus','--method','org.freedesktop.DBus.Properties.Get','org.a11y.Status','IsEnabled'],text=True).strip()})
if __name__=='__main__': main()
