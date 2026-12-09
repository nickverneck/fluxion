#!/usr/bin/env python3
import importlib.util, json, sys, time
from pathlib import Path

ROOT=Path(__file__).resolve().parent
PREFIX=(sys.argv[1]+'-') if len(sys.argv)>1 else ''
spec=importlib.util.spec_from_file_location('critic_driver',ROOT/'critic_driver.py')
d=importlib.util.module_from_spec(spec); sys.modules['critic_driver']=d; spec.loader.exec_module(d)

def named_rows():
    return [(n,d.row(n)) for n in d.nodes() if d.node_name(n)]

def exact(rows,name):
    return next(((n,r) for n,r in rows if r['name']==name),None)

rows=named_rows()
run=exact(rows,'Run Until')
if not run:
    raise SystemExit('Run Until is not enabled before active-run attempt')
started=time.monotonic()
ok=run[0].do_action(0)
print(json.dumps({'event':'run-until-activation','ok':bool(ok),'elapsed_s':time.monotonic()-started,'button':run[1]}))
if not ok: raise SystemExit('Run Until activation failed')

deadline=time.monotonic()+6
active=None
while time.monotonic()<deadline:
    rows=named_rows()
    cancel=next(((n,r) for n,r in rows if r['name'].startswith('Cancel')),None)
    run_button=next((r for _,r in rows if r['name'].startswith('Run Until')),None)
    statuses=[r for _,r in rows if r['role']=='status bar' and r['name']]
    progress=[r for _,r in rows if r['role']=='panel' and (r['name'].startswith('Running') or r['name'].startswith('Paused'))]
    if cancel and cancel[1]['enabled']:
        active={'elapsed_s':time.monotonic()-started,'cancel':cancel[1],'run_until':run_button,'status_bars':statuses,'progress_panels':progress}
        break
    if any(s['name'].startswith(('Simulation complete','Simulation canceled','Simulation stopped')) for s in statuses):
        break
    time.sleep(.005)

if active:
    payload={'event':'active-run-before-cancel','client':d.client(),'state':active}
    (ROOT/(PREFIX+'active-run-before-cancel.json')).write_text(json.dumps(payload,indent=2,ensure_ascii=False)+'\n')
    d.capture(PREFIX+'active-run-before-cancel')
    rows=named_rows(); cancel=next(((n,r) for n,r in rows if r['name']=='Cancel'),None)
    if cancel and cancel[1]['enabled']:
        cancel_started=time.monotonic(); ok=cancel[0].do_action(0)
        print(json.dumps({'event':'cancel-action','ok':bool(ok),'enabled':cancel[1]['enabled'],'latency_to_action_s':cancel_started-started,'activation_s':time.monotonic()-cancel_started,'button':cancel[1]}))
        time.sleep(.2)
        d.snapshot(PREFIX+'after-run-cancel')
        rows=named_rows()
        print(json.dumps({'event':'after-run-cancel-state','statuses':[r for _,r in rows if r['role']=='status bar' and r['name']],'panels':[r for _,r in rows if r['role']=='panel' and r['name'].startswith(('Canceled at','Complete ·','Simulation result metrics'))]}))
    else:
        print(json.dumps({'event':'cancel-raced-to-terminal','current_cancel':cancel[1] if cancel else None}))
else:
    print(json.dumps({'event':'no-active-cancel-state-observed','elapsed_s':time.monotonic()-started,'cancel':cancel[1] if cancel else None,'run_until':run_button,'status_bars':statuses,'progress_panels':progress}))
    d.snapshot(PREFIX+'run-cancel-too-fast-or-terminal')
