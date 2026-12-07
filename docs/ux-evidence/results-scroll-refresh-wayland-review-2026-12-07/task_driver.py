#!/usr/bin/python3
import json, subprocess, time
from pathlib import Path
import gi
gi.require_version('Atspi','2.0')
from gi.repository import Atspi

ROOT = Path(__file__).resolve().parent
PID = 502477
APP = 'electrocad-workbench-prototype'
WINDOW = None
Atspi.init()

def stamp(): return time.monotonic_ns()
def log(action, **fields):
    row = {'action': action, 'at_ns': stamp(), **fields}
    with (ROOT/'task-log.jsonl').open('a') as f: f.write(json.dumps(row, ensure_ascii=False)+'\n')
    print(json.dumps(row, ensure_ascii=False), flush=True)
def hypr(code):
    out = subprocess.check_output(['hyprctl','eval',code], text=True).strip()
    if out != 'ok': raise RuntimeError(out)
def clients(): return json.loads(subprocess.check_output(['hyprctl','clients','-j'],text=True))
def win():
    result = next((c for c in clients() if c['pid'] == PID), None)
    if result is None: raise RuntimeError(f'Workbench pid {PID} is not mapped')
    return result
def app():
    desktop = Atspi.get_desktop(0)
    for i in range(desktop.get_child_count()):
        child = desktop.get_child_at_index(i)
        if child and child.get_name() == APP and child.get_process_id() == PID: return child
    raise RuntimeError('AT-SPI app node missing')
def walk(node):
    yield node
    for i in range(node.get_child_count()):
        child = node.get_child_at_index(i)
        if child: yield from walk(child)
def nodes(): return list(walk(app()))
def name(node): return node.get_name() or ''
def row(node):
    state = node.get_state_set()
    item = {'name':name(node),'role':node.get_role_name()}
    for field, state_name in [('enabled','ENABLED'),('sensitive','SENSITIVE'),('focused','FOCUSED'),('selected','SELECTED'),('showing','SHOWING'),('visible','VISIBLE')]:
        item[field] = state.contains(getattr(Atspi.StateType,state_name))
    try:
        if node.get_role_name() == 'entry': item['value'] = Atspi.Text.get_text(node,0,-1)
    except Exception: pass
    try:
        description = node.get_description()
        if description: item['description'] = description
    except Exception: pass
    try:
        b = Atspi.Component.get_extents(node,Atspi.CoordType.SCREEN)
        item['extents'] = {'x':b.x,'y':b.y,'width':b.width,'height':b.height}
    except Exception: pass
    return item
def rows(): return [row(n) for n in nodes() if name(n)]
def exact(label):
    for n in nodes():
        if name(n) == label: return n
    raise RuntimeError('missing AT-SPI node '+repr(label))
def click_action(label):
    n = exact(label)
    count = n.get_n_actions()
    ok = count > 0 and n.do_action(0)
    log('atspi-action',name=label,action_count=count,ok=bool(ok),state=row(n))
    if not ok: raise RuntimeError('AT-SPI action failed '+label)
def send_key(key, mods=''):
    global WINDOW
    if WINDOW is None: WINDOW = 'address:'+win()['address']
    code = 'hl.dispatch(hl.dsp.send_shortcut({window='+json.dumps(WINDOW)+',mods='+json.dumps(mods)+',key='+json.dumps(key)+'}))'
    hypr(code)
    log('injected-key',key=key,mods=mods,window=WINDOW)
def screenshot(label,w,h):
    path=ROOT/(label+'.png')
    subprocess.run(['grim','-g',f'100,100 {w}x{h}',str(path)],check=True)
    log('screenshot',label=label,path=str(path),window=win())
def resize(w,h):
    c=win(); addr='address:'+c['address']
    hypr('hl.dispatch(hl.dsp.window.resize({window='+json.dumps(addr)+',x='+str(w)+',y='+str(h)+',relative=false}))')
    hypr('hl.dispatch(hl.dsp.window.move({window='+json.dumps(addr)+',x=100,y=100,relative=false}))')
    time.sleep(.7)
    c=win()
    if c['size'] != [w,h] or c['at'] != [100,100]: raise RuntimeError(f'resize mismatch: {c["at"]} {c["size"]}')
    log('resize',size=[w,h],window={'at':c['at'],'size':c['size'],'xwayland':c['xwayland']})
def save_snapshot(label):
    current=rows()
    path=ROOT/(label+'.json')
    path.write_text(json.dumps({'label':label,'pid':PID,'window':{k:win()[k] for k in ['pid','address','workspace','at','size','floating','xwayland']},'rows':current},ensure_ascii=False,indent=2)+'\n')
    log('snapshot',label=label,path=str(path),row_count=len(current))
    return current
def semantic(current):
    prefixes=('Project name','Battery:','Outbound wire:','Return wire:','Load:','Sample ','Complete ·','Battery chemical decrease:','Battery internal-resistance heat:','Battery polarization-resistor heat:','Polarization-capacitor stored energy change:','Load energy:','Wire stored heat','Net wire-to-ambient convection','Numerical residual:')
    fields=('name','role','enabled','sensitive','selected','value')
    return [{key:r.get(key) for key in fields} for r in current if r['name'].startswith(prefixes)]
def inspect_size(w,h):
    resize(w,h)
    results=exact('Show Results view')
    if not row(results)['selected']: click_action('Show Results view')
    if not exact('Show Results view').grab_focus(): raise RuntimeError('could not focus Results view')
    send_key('HOME')
    time.sleep(.35)
    before=save_snapshot(f'before-end-{w}x{h}')
    screenshot(f'before-end-{w}x{h}',w,h)
    before_sem=semantic(before)
    send_key('END')
    time.sleep(.75)
    after=save_snapshot(f'after-end-{w}x{h}')
    screenshot(f'after-end-{w}x{h}',w,h)
    chip=[r for r in after if r['name'].startswith('Results scroll position:')]
    up=[r for r in after if r['name'].startswith('Scroll Results upward')]
    first=[r for r in after if r['name'].startswith('Battery chemical decrease:')]
    if len(chip)!=1 or chip[0]['name'].endswith(': top'):
        raise AssertionError(f'End did not refresh position from top at {w}x{h}: {chip}')
    if len(up)!=1 or not up[0]['enabled']:
        raise AssertionError(f'Up control did not enable after End at {w}x{h}: {up}')
    first_bounds=first[0].get('extents') if first else None
    if len(first)!=1 or not first[0]['showing'] or not first_bounds or first_bounds['y'] < 180 or first_bounds['y']+first_bounds['height'] > h:
        raise AssertionError(f'First ledger row not inside the visible Results content after End at {w}x{h}: {first}')
    if semantic(after)!=before_sem:
        raise AssertionError(f'End changed semantic state at {w}x{h}')
    log('end-assertion',size=[w,h],position=chip[0]['name'],up_enabled=up[0]['enabled'],first_energy=first[0])

    click_action('Show cumulative energy ledger')
    time.sleep(.35)
    ledger=save_snapshot(f'ledger-jump-{w}x{h}')
    screenshot(f'ledger-jump-{w}x{h}',w,h)
    if semantic(ledger)!=before_sem: raise AssertionError(f'Ledger action changed run/project state at {w}x{h}')
    if not any(r['name'].startswith('Battery chemical decrease:') and r['showing'] for r in ledger):
        raise AssertionError(f'Ledger action did not show first cumulative row at {w}x{h}')

    click_action('Show energy residual tolerance assessment')
    time.sleep(.35)
    tolerance=save_snapshot(f'tolerance-jump-{w}x{h}')
    screenshot(f'tolerance-jump-{w}x{h}',w,h)
    if semantic(tolerance)!=before_sem: raise AssertionError(f'Tolerance action changed run/project state at {w}x{h}')
    for prefix in ['Absolute tolerance · J','Relative tolerance · fraction','Apply energy residual tolerance and assess ledger']:
        match=[r for r in tolerance if r['name'].startswith(prefix)]
        if len(match)!=1 or not match[0]['showing']:
            raise AssertionError(f'Tolerance control not showing at {w}x{h}: {prefix} {match}')
    log('tolerance-assertion',size=[w,h],controls=[r['name'] for r in tolerance if r['name'].startswith(('Absolute tolerance · J','Relative tolerance · fraction','Apply energy residual tolerance and assess ledger'))])

def main():
    before_desktop={'workspace':json.loads(subprocess.check_output(['hyprctl','activeworkspace','-j'],text=True)),'clients':clients(),'toolkit_accessibility':subprocess.check_output(['gsettings','get','org.gnome.desktop.interface','toolkit-accessibility'],text=True).strip(),'screen_reader':subprocess.check_output(['gsettings','get','org.gnome.desktop.a11y.applications','screen-reader-enabled'],text=True).strip()}
    (ROOT/'desktop-before.json').write_text(json.dumps(before_desktop,ensure_ascii=False,indent=2)+'\n')
    log('review-start',desktop=before_desktop)
    if win()['xwayland']: raise RuntimeError('Workbench is not native Wayland')
    screenshot('results-before-retest-1256x756',1256,756)
    click_action('Run 1 hour')
    deadline=time.monotonic()+120
    while time.monotonic()<deadline:
        current=rows()
        if any(r['name']=='Complete · reached t = 3600.000 s' for r in current) and any(r['name'].startswith('Sample 3600 of 3600') for r in current): break
        time.sleep(.2)
    else: raise TimeoutError('One-hour run did not complete')
    time.sleep(.35)
    save_snapshot('one-hour-complete-1256x756')
    log('one-hour-complete',status='Complete · reached t = 3600.000 s',sample='Sample 3600 of 3600 · t = 3600 s')
    inspect_size(1000,700)
    inspect_size(1256,756)
    click_action('Show Viewport view')
    time.sleep(.6)
    screenshot('viewport-after-scroll-1256x756',1256,756)
    save_snapshot('viewport-after-scroll-1256x756')
    log('review-complete',window=win())

if __name__ == '__main__': main()
