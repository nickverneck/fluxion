#!/usr/bin/python3
import json, sys, time
from pathlib import Path

old_live = Path('/home/nick/dev/fluxion/docs/ux-evidence/full-workbench-task-critic-wayland-2026-12-04/live')
sys.path.insert(0, str(old_live))
import task_driver as d

d.ROOT = Path(__file__).resolve().parent
d.PID = int((d.ROOT / 'test-pid.txt').read_text().strip())
d.WINDOW = None

def full_text_snapshot(label):
    allnodes, rows = d.snap(label)
    out=[]
    for n in allnodes:
        item=d.row(n)
        if not item.get('name'):
            try:
                if n.get_role_name() not in ('text', 'label'):
                    continue
            except Exception:
                continue
        try:
            text=d.Atspi.Text.get_text(n,0,-1)
            if text:
                item['text']=text
        except Exception:
            pass
        try:
            parent=n.get_parent()
            if parent:
                item['parent_name']=d.name(parent)
                item['parent_role']=parent.get_role_name()
        except Exception:
            pass
        out.append(item)
    path=d.ROOT/(label+'-text.json')
    path.write_text(json.dumps({'label':label,'pid':d.PID,'nodes':out},ensure_ascii=False,indent=2)+'\n')
    d.log('text-interface-snapshot',label=label,path=str(path),node_count=len(out))
    return allnodes,rows,out

def wait_complete():
    deadline=time.monotonic()+45
    while time.monotonic()<deadline:
        rows=d.relevant()
        if any(r['name'].startswith('Sample 3 of 3') for r in rows) and any(r['name']=='Complete · reached t = 3.000 s' for r in rows):
            return rows
        time.sleep(.1)
    raise TimeoutError('3s run did not complete: '+repr(d.relevant()))

def save_tree_at_size(label,w,h):
    d.exact('Show Results view').grab_focus()
    d.send_key('END'); time.sleep(.35)
    full_text_snapshot(label)
    d.save_relevant(label+'-relevant')
    d.screenshot(label,w,h)

def main():
    d.log('test-start',window=d.win(),toolkit_accessibility=d.subprocess.check_output(['gsettings','get','org.gnome.desktop.interface','toolkit-accessibility'],text=True).strip(),screen_reader=d.subprocess.check_output(['gsettings','get','org.gnome.desktop.a11y.applications','screen-reader-enabled'],text=True).strip())
    d.snap('initial-full-1000x700')
    d.screenshot('initial-design-1000x700',1000,700)
    d.click_action('Load: 24.00 Ω resistive'); time.sleep(.3)
    d.set_entry('Load resistance in ohms','12')
    d.pointer_click(d.exact('Apply load resistance'))
    time.sleep(.4)
    d.save_relevant('load-applied-1000x700')
    d.snap('load-applied-full-1000x700')
    d.screenshot('load-applied-1000x700',1000,700)
    d.set_entry('Absolute simulation target time in seconds','3')
    d.pointer_click(d.exact('Run Until'))
    d.log('run-activation',button=d.row(d.exact('Run Until')))
    rows=wait_complete(); time.sleep(.3)
    d.save_relevant('run-complete-1000x700')
    d.snap('run-complete-full-1000x700')
    d.screenshot('run-complete-1000x700',1000,700)
    # The previous action targets retained sample 2 while the run ledger remains at t=3 s.
    prev=next(r['name'] for r in d.relevant() if r['name'].startswith('Previous retained simulation sample') and r['enabled'])
    d.click_action(prev); time.sleep(.35)
    d.save_relevant('sample-two-1000x700')
    full_text_snapshot('sample-two-full-1000x700')
    d.screenshot('sample-two-1000x700',1000,700)
    if not any(r['name'].startswith('Sample 2 of 3') for r in d.relevant()):
        raise AssertionError('Previous did not select sample 2 at 1000x700')
    save_tree_at_size('ledger-1000x700',1000,700)
    d.resize(1256,756)
    save_tree_at_size('ledger-1256x756',1256,756)
    d.screenshot('sample-two-1256x756',1256,756)
    # Check design selection/value/result survive the view transition; do not save.
    d.click_action('Show Design view'); time.sleep(.35)
    d.save_relevant('returned-design-1256x756')
    d.snap('returned-design-full-1256x756')
    d.screenshot('returned-design-1256x756',1256,756)
    d.log('final-state',window=d.win(),rows=d.relevant())

if __name__=='__main__': main()
