#!/usr/bin/env python3
"""Capture 1256x756 Return selection from the exact instrumented source variants."""
from __future__ import annotations
import hashlib, importlib.util, json, os, subprocess, sys, time
from pathlib import Path
ROOT=Path('/home/nick/dev/fluxion')
OUT=ROOT/'docs/ux-evidence/fresh-wayland-ux-critic-simulation-metrics-2026-12-07'
DEST=OUT/'verified-variant-return'
spec=importlib.util.spec_from_file_location('critic_driver',OUT/'critic_driver.py')
d=importlib.util.module_from_spec(spec); sys.modules['critic_driver']=d; spec.loader.exec_module(d)
APP='com.electrocad.workbench'
def sha(path): return hashlib.sha256(Path(path).read_bytes()).hexdigest()
def gdbus(value): return subprocess.run(['gdbus','call','--session','--dest','org.a11y.Bus','--object-path','/org/a11y/bus','--method','org.freedesktop.DBus.Properties.Set','org.a11y.Status','IsEnabled',f'<{str(value).lower()}>'],check=True,text=True,capture_output=True).stdout.strip()
def clients(): return json.loads(subprocess.check_output(['hyprctl','clients','-j'],text=True))
def check_return():
    rows=[d.row(n) for n in d.nodes() if n.get_role_name()=='tree item' and d.row(n)['selected']]
    if len(rows)!=1 or not rows[0]['name'].startswith('Return wire:'): raise RuntimeError(f'incorrect selected TreeItem: {rows}')
    props=any(d.node_name(n)=='Properties for Return wire' for n in d.nodes())
    if not props: raise RuntimeError('Return inspector is not active')
    return rows[0]

def run_one(name,binary,source_hash):
    binary=Path(binary)
    expected={'vec':'2d51208bae75784a077590a3f341911b9c2eff387b2ab2be1c421a2bd3dd0d54','array':'e43446d32ad008a7fea6f03027fef2113f7b51a563a7753cbb5bcfe509d1c30b'}[name]
    if sha(binary)!=expected: raise RuntimeError(f'{name} binary hash mismatch')
    if (DEST/f'{name}-1256x756-return.png').exists(): raise RuntimeError('preserving existing capture')
    d.hypr(f'''if ElectroCADUxCriticRule then ElectroCADUxCriticRule:set_enabled(false) end
ElectroCADUxCriticRule = hl.window_rule({{name="electrocad-ux-critic-variant-return",match={{class="{APP}"}},float=true,size={{1256,756}},center=true}})
hl.dispatch(hl.dsp.focus({{workspace="3"}}))''')
    env=os.environ.copy(); env.pop('DISPLAY',None); env.update({'XDG_SESSION_TYPE':'wayland','WAYLAND_DISPLAY':os.environ.get('WAYLAND_DISPLAY','wayland-1'),'ELECTROCAD_FRAME_PACING_DIAGNOSTICS':'1','ELECTROCAD_FRAME_PACING_WINDOW_SIZE':'1256x756','ELECTROCAD_METRIC_CONSTRUCTION_DIAGNOSTICS':'1'})
    with (DEST/f'{name}.log').open('wb') as log:
        p=subprocess.Popen([str(binary)],cwd=ROOT,env=env,stdout=log,stderr=subprocess.STDOUT)
        try:
            for _ in range(300):
                c=next((c for c in clients() if c.get('class')==APP and c.get('pid')==p.pid),None)
                if c: break
                if p.poll() is not None: raise RuntimeError(f'{name} process exited early')
                time.sleep(.1)
            if not c or c['size']!=[1256,756] or c['xwayland'] or c['workspace']['name']!='3': raise RuntimeError(f'invalid client: {c}')
            d.click('Return wire: Cu · AWG 12 · 2.00 m')
            selected=check_return()
            label=f'verified-{name}-return-1256x756'
            d.snapshot(label); d.capture(label)
            meta={'variant':name,'source_sha256':source_hash,'binary_sha256':expected,'native_wayland':True,'xwayland':False,'logical_client_size':[1256,756],'workspace':'3','selected_tree_item':selected,'matching_inspector':'Properties for Return wire','selected_route_visible':True,'no_project_edit_or_save':True,'simulation_started':False,'screenshot':f'{name}-1256x756-return.png'}
            (DEST/f'{name}-1256x756-return.json').write_text(json.dumps(meta,indent=2,ensure_ascii=False)+'\n')
            print(name,'verified',selected,flush=True)
        finally:
            if p.poll() is None:
                p.terminate()
                try:p.wait(timeout=5)
                except subprocess.TimeoutExpired:p.kill();p.wait(timeout=5)

before={
 'workspace':json.loads(subprocess.check_output(['hyprctl','activeworkspace','-j'],text=True)),
 'cursor':json.loads(subprocess.check_output(['hyprctl','cursorpos','-j'],text=True)),
 'clients':clients(),
}
if any(c.get('class')==APP for c in before['clients']): raise RuntimeError('pre-existing Workbench; aborting')
(DEST/'desktop-before.json').write_text(json.dumps(before,indent=2)+'\n')
was='true' in subprocess.check_output(['gdbus','call','--session','--dest','org.a11y.Bus','--object-path','/org/a11y/bus','--method','org.freedesktop.DBus.Properties.Get','org.a11y.Status','IsEnabled'],text=True).lower()
try:
    gdbus(True)
    run_one('vec','/tmp/electrocad-vec-instrumented','9d80ca0995cd0a3337d8623602dbbd0e8631591b54fc768eab150d6195d6842d')
    run_one('array','/tmp/electrocad-array-instrumented','cee26712197524e2cb8ea363393054b73a0149d2e9e1972adef2cb0c85b4f90d')
finally:
    try:d.hypr('if ElectroCADUxCriticRule then ElectroCADUxCriticRule:set_enabled(false) end')
    except Exception:pass
    cur=before['cursor']; ws=str(before['workspace'].get('name','1'))
    d.hypr(f"hl.dispatch(hl.dsp.cursor.move({{x={cur['x']},y={cur['y']}}}))")
    d.hypr(f'hl.dispatch(hl.dsp.focus({{workspace={json.dumps(ws)}}}))')
    original=next((x for x in before['clients'] if x.get('class')=='com.mitchellh.ghostty'),None)
    if original: subprocess.run(['hyprctl','dispatch','focuswindow',f"address:{original['address']}"],capture_output=True,text=True)
    gdbus(was)
after={'workspace':json.loads(subprocess.check_output(['hyprctl','activeworkspace','-j'],text=True)),'cursor':json.loads(subprocess.check_output(['hyprctl','cursorpos','-j'],text=True)),'clients':clients()}
(DEST/'desktop-after.json').write_text(json.dumps(after,indent=2)+'\n')
if before['workspace'].get('name')!=after['workspace'].get('name') or before['cursor']!=after['cursor'] or sorted((x.get('class'),x.get('title')) for x in before['clients'])!=sorted((x.get('class'),x.get('title')) for x in after['clients']): raise RuntimeError('desktop restoration mismatch')
print('desktop restored',flush=True)
