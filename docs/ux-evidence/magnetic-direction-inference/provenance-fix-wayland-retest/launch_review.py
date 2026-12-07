#!/usr/bin/env python3
import json, os, subprocess, time
from pathlib import Path
ROOT=Path('/home/nick/dev/fluxion')
OUT=Path(__file__).resolve().parent
BIN=ROOT/'target/workbench-ui/debug/electrocad-workbench-prototype'
CLASS='com.electrocad.workbench'

def run(args):
    return subprocess.run(args,text=True,capture_output=True,check=True).stdout.strip()
clients=json.loads(run(['hyprctl','-j','clients']))
if any(c.get('class')==CLASS for c in clients):
    raise SystemExit('A Workbench client already exists; preserving it and aborting.')
rule='''ElectroCADMagneticInferenceRule = hl.window_rule({name="electrocad-magnetic-inference",match={class="com.electrocad.workbench"},float=true,size={1000,700},center=true})\nhl.dispatch(hl.dsp.focus({workspace="3"}))'''
result=run(['hyprctl','eval',rule])
if result!='ok': raise SystemExit('temporary rule/focus failed: '+result)
env=os.environ.copy(); env.pop('DISPLAY',None); env['XDG_SESSION_TYPE']='wayland'; env.setdefault('WAYLAND_DISPLAY','wayland-1')
log=(OUT/'workbench.log').open('wb')
proc=subprocess.Popen([str(BIN)],cwd=ROOT,env=env,stdout=log,stderr=subprocess.STDOUT,start_new_session=True)
(OUT/'pid.txt').write_text(str(proc.pid)+'\n')
for _ in range(300):
    rows=json.loads(run(['hyprctl','-j','clients']))
    window=next((c for c in rows if c.get('pid')==proc.pid),None)
    if window: break
    if proc.poll() is not None: raise SystemExit(f'Workbench exited with {proc.returncode}; see workbench.log')
    time.sleep(.1)
if not window: raise SystemExit('Workbench did not map within 30 seconds')
if window['class']!=CLASS or window['xwayland'] or window['size']!=[1000,700]:
    raise SystemExit('Unexpected client/backend/size: '+json.dumps(window))
(OUT/'launch-client.json').write_text(json.dumps(window,indent=2)+'\n')
print(json.dumps({'pid':proc.pid,'window':window},indent=2))
