#!/usr/bin/python3
import json, os, subprocess, sys, time
from pathlib import Path
import gi
gi.require_version('Atspi','2.0')
from gi.repository import Atspi

ROOT=Path(__file__).resolve().parent
PID=int((ROOT/'test-pid.txt').read_text().strip())
APP='electrocad-workbench-prototype'
WINDOW=None
Atspi.init()

def mono(): return time.monotonic_ns()
def log(action, **fields):
    row={'action':action,'at_ns':mono(),**fields}
    with (ROOT/'task-log.jsonl').open('a') as f: f.write(json.dumps(row,ensure_ascii=False)+'\n')
    print(json.dumps(row,ensure_ascii=False),flush=True)
def hypr(code):
    out=subprocess.check_output(['hyprctl','eval',code],text=True).strip()
    if out!='ok': raise RuntimeError(out)
def win():
    cs=json.loads(subprocess.check_output(['hyprctl','clients','-j'],text=True))
    c=next((x for x in cs if x['pid']==PID),None)
    if c is None: return None
    return c
def app():
    d=Atspi.get_desktop(0)
    for i in range(d.get_child_count()):
        n=d.get_child_at_index(i)
        if n and n.get_name()==APP and n.get_process_id()==PID: return n
    raise RuntimeError('AT-SPI app node missing for PID '+str(PID))
def walk(n):
    yield n
    for i in range(n.get_child_count()):
        c=n.get_child_at_index(i)
        if c: yield from walk(c)
def nodes(): return list(walk(app()))
def name(n): return n.get_name() or ''
def state(n):
    s=n.get_state_set()
    return {k:s.contains(getattr(Atspi.StateType,v)) for k,v in [('enabled','ENABLED'),('sensitive','SENSITIVE'),('focused','FOCUSED'),('selected','SELECTED'),('showing','SHOWING'),('visible','VISIBLE')]}
def row(n):
    r={'name':name(n),'role':n.get_role_name(),**state(n)}
    try:
        if n.get_role_name()=='entry': r['value']=Atspi.Text.get_text(n,0,-1)
    except Exception: pass
    try:
        d=n.get_description()
        if d: r['description']=d
    except Exception: pass
    try:
        b=Atspi.Component.get_extents(n,Atspi.CoordType.SCREEN)
        r['extents']={'x':b.x,'y':b.y,'width':b.width,'height':b.height}
    except Exception: pass
    return r
def snap(label):
    allnodes=nodes()
    rows=[row(n) for n in allnodes if name(n)]
    path=ROOT/(label+'.json')
    path.write_text(json.dumps({'label':label,'pid':PID,'window':{k:win()[k] for k in ['pid','address','workspace','at','size','floating','xwayland']},'rows':rows},ensure_ascii=False,indent=2)+'\n')
    log('snapshot',label=label,path=str(path),row_count=len(rows),window=win())
    return allnodes,rows
def exact(nm):
    for n in nodes():
        if name(n)==nm: return n
    raise RuntimeError('missing exact name '+repr(nm))
def pref(prefix):
    for n in nodes():
        if name(n).startswith(prefix): return n
    raise RuntimeError('missing prefix '+repr(prefix))
def click_action(nm):
    n=exact(nm); count=n.get_n_actions(); ok=count>0 and n.do_action(0)
    log('atspi-action',name=nm,action_count=count,ok=bool(ok),state=row(n))
    if not ok: raise RuntimeError('AT-SPI action failed '+nm)
    return n
def send_key(key,mods=''):
    global WINDOW
    if WINDOW is None: WINDOW='address:'+win()['address']
    code='hl.dispatch(hl.dsp.send_shortcut({window='+json.dumps(WINDOW)+',mods='+json.dumps(mods)+',key='+json.dumps(key)+'}))'
    start=mono(); hypr(code); log('injected-key',key=key,mods=mods,window=WINDOW,dispatch_ms=(mono()-start)/1e6)
def set_entry(nm,value):
    n=exact(nm)
    ok=n.grab_focus(); log('entry-focus',name=nm,ok=bool(ok),before=row(n))
    if not ok: raise RuntimeError('could not focus entry '+nm)
    time.sleep(.2); send_key('a','CTRL'); time.sleep(.1)
    for ch in value: send_key(ch); time.sleep(.08)
    actual=Atspi.Text.get_text(n,0,-1)
    log('entry-set',name=nm,requested=value,actual=actual,after=row(n))
    if actual!=value: raise RuntimeError('entry mismatch '+nm+': '+repr(actual))
def screenshot(label,w,h):
    path=ROOT/(label+'.png')
    subprocess.run(['grim','-g',f'100,100 {w}x{h}',str(path)],check=True)
    log('screenshot',label=label,path=str(path),window=win())
    return path
def resize(w,h):
    c=win(); addr='address:'+c['address']
    hypr(f'hl.dispatch(hl.dsp.window.resize({{window={json.dumps(addr)},x={w},y={h},relative=false}}))')
    hypr(f'hl.dispatch(hl.dsp.window.move({{window={json.dumps(addr)},x=100,y=100,relative=false}}))')
    time.sleep(.7)
    c=win()
    if c['size'] != [w,h] or c['at'] != [100,100]: raise RuntimeError('resize mismatch '+repr((c['at'],c['size'])))
    log('resize',size=[w,h],client={'at':c['at'],'size':c['size']})
def pointer_click(node):
    # AccessKit extents are surface-relative in this app/session; translate to global coordinates.
    b=Atspi.Component.get_extents(node,Atspi.CoordType.SCREEN)
    c=win(); x=c['at'][0]+b.x+b.width//2; y=c['at'][1]+b.y+b.height//2
    hypr(f'hl.dispatch(hl.dsp.cursor.move({{x={x},y={y}}}))')
    time.sleep(.12)
    WINDOW='address:'+c['address']
    hypr('hl.dispatch(hl.dsp.send_shortcut({window='+json.dumps(WINDOW)+',mods="",key="mouse:272"}))')
    log('injected-pointer-click',name=name(node),screen_xy=[x,y],reported_extents={'x':b.x,'y':b.y,'width':b.width,'height':b.height},window=WINDOW)
def relevant():
    keys=('Battery:', 'Outbound wire:', 'Return wire:', 'Load:', 'Load resistance', 'Absolute simulation target time', 'Run Until', 'Current chart,', 'Terminal/load chart,', 'Wire temp chart,', 'Sample ', 'Previous retained simulation sample', 'Next retained simulation sample', 'Show exact sample values', 'Hide exact sample values', 'Show Results view', 'Show Design view', 'Complete ·', 'Simulation complete', 'Input energy', 'Output energy', 'Stored energy', 'Dissipated energy', 'Conservation', 'Residual', 'Ledger', 'Tolerance', 'Battery chemical', 'Battery internal', 'Load energy', 'wire')
    return [row(n) for n in nodes() if name(n).startswith(keys)]
def save_relevant(label):
    path=ROOT/(label+'.json')
    path.write_text(json.dumps({'label':label,'rows':relevant()},ensure_ascii=False,indent=2)+'\n')
    log('relevant-accessibility',label=label,path=str(path),rows=relevant())
def main():
    log('test-start',window=win(),gsettings_toolkit=subprocess.check_output(['gsettings','get','org.gnome.desktop.interface','toolkit-accessibility'],text=True).strip(),screen_reader=subprocess.check_output(['gsettings','get','org.gnome.desktop.a11y.applications','screen-reader-enabled'],text=True).strip())
    snap('initial-full-1256x756')
    screenshot('initial-design-1256x756',1256,756)
    resize(1000,700)
    snap('initial-full-1000x700')
    screenshot('initial-design-1000x700',1000,700)
    # select Load, record the inspector, and change the load by injected keyboard input.
    click_action('Load: 24.00 Ω resistive')
    time.sleep(.2); save_relevant('load-selected-before-edit')
    set_entry('Load resistance in ohms','12')
    # Pointer activation of Apply exercises the visible control. Then observe retained values.
    pointer_click(exact('Apply load resistance'))
    time.sleep(.4); save_relevant('load-applied-1000x700'); snap('load-applied-full-1000x700'); screenshot('load-applied-1000x700',1000,700)
    # Set a short run and activate Run Until by injected pointer at 1000x700.
    set_entry('Absolute simulation target time in seconds','3')
    run_button=exact('Run Until')
    pointer_click(run_button)
    log('run-activation',run_button=row(run_button),target_entry=row(exact('Absolute simulation target time in seconds')))
    deadline=time.monotonic()+30
    while time.monotonic()<deadline:
        rows=relevant()
        if any(r['name'].startswith('Sample 3 of 3') for r in rows) and any(r['name']=='Complete · reached t = 3.000 s' for r in rows): break
        time.sleep(.1)
    else: raise TimeoutError('3s run did not complete; '+repr(rows))
    time.sleep(.3)
    save_relevant('run-complete-results-1000x700')
    snap('run-complete-full-1000x700')
    screenshot('run-complete-1000x700',1000,700)
    # Switch to Results if initial focus remained Design (Run Until may switch automatically).
    rr=relevant()
    if not any(r['name']=='Show Results view' and r.get('selected') for r in rr):
        click_action('Show Results view'); time.sleep(.5)
    save_relevant('results-header-1000x700')
    # Chart summaries, sample, keyboard focus traversal and exact-values disclosure.
    chart_rows=[r for r in relevant() if r['name'].startswith(('Current chart,','Terminal/load chart,','Wire temp chart,'))]
    log('chart-summary-check',size=[1000,700],charts=chart_rows)
    # Navigate one retained sample back and forward, recording focus/summary changes.
    if any(r['name'].startswith('Previous retained simulation sample') and r['enabled'] for r in relevant()):
        click_action(next(r['name'] for r in relevant() if r['name'].startswith('Previous retained simulation sample') and r['enabled']))
        time.sleep(.2); save_relevant('sample-previous-1000x700')
        click_action(next(r['name'] for r in relevant() if r['name'].startswith('Next retained simulation sample') and r['enabled']))
        time.sleep(.2); save_relevant('sample-next-1000x700')
    # Capture run-level energy ledger; scroll to the bottom using keyboard on Results container.
    # Save full accessible tree first since the ledger may be below the viewport.
    allnodes,_=snap('results-tree-pre-ledger-1000x700')
    # Try End on the selected Results view to expose ledger; also click visible Down if present.
    try:
        results=exact('Show Results view'); results.grab_focus(); send_key('END'); time.sleep(.25)
    except Exception as e: log('ledger-scroll-attempt',error=repr(e))
    save_relevant('results-ledger-1000x700')
    screenshot('results-ledger-1000x700',1000,700)
    # Resize without changing the result, check charts and ledger at 1256x756.
    resize(1256,756)
    snap('results-full-1256x756')
    save_relevant('results-summary-1256x756')
    screenshot('results-1256x756',1256,756)
    # Return to Design and verify resistance and model labels after result view transition.
    try:
        click_action('Show Design view')
    except RuntimeError:
        click_action('Show Design view')
    time.sleep(.3); save_relevant('returned-design-1256x756'); snap('returned-design-full-1256x756'); screenshot('returned-design-1256x756',1256,756)
    # final state summary in log
    log('final',window=win(),rows=relevant())
if __name__=='__main__': main()
