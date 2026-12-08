#!/usr/bin/env python3
"""Targeted current-head Wayland regression walk for Field/Ledger/Tolerance, keyboard, and active-run UX."""
from __future__ import annotations
import importlib.util, json, os, subprocess, sys, time
from pathlib import Path
ROOT = Path(__file__).resolve().parent
REPO = Path('/home/nick/dev/fluxion')
spec = importlib.util.spec_from_file_location('critic_driver', ROOT / 'critic_driver.py')
d = importlib.util.module_from_spec(spec); sys.modules['critic_driver'] = d; spec.loader.exec_module(d)
CLASS = 'com.electrocad.workbench'

def command(args): return subprocess.run(args, check=True, text=True, capture_output=True).stdout.strip()
def a11y(enabled):
    command(['gdbus','call','--session','--dest','org.a11y.Bus','--object-path','/org/a11y/bus','--method','org.freedesktop.DBus.Properties.Set','org.a11y.Status','IsEnabled',f'<{str(enabled).lower()}>'])
def install_rule(w,h):
    d.hypr(f'''if ElectroCADRound54Rule then ElectroCADRound54Rule:set_enabled(false) end
ElectroCADRound54Rule = hl.window_rule({{name="electrocad-round54",match={{class="{CLASS}"}},float=true,size={{{w},{h}}},center=true}})
hl.dispatch(hl.dsp.focus({{workspace="3"}}))''')
def role(n): return d.row(n)
def named_rows(): return [role(n) for n in d.nodes() if d.node_name(n)]
def save(label): d.snapshot(label); d.capture(label)
def click(name): d.click(name)
def key(name):
    command(['/tmp/electrocad-uxinput.py','key',name]); time.sleep(.25)
def type_digits(s):
    from evdev import UInput, ecodes as e
    codes=[getattr(e,{'0':'KEY_0','1':'KEY_1','2':'KEY_2','3':'KEY_3','4':'KEY_4','5':'KEY_5','6':'KEY_6','7':'KEY_7','8':'KEY_8','9':'KEY_9'}[c]) for c in s]
    with UInput({e.EV_KEY:list(set(codes))}, name='electrocad-round54-keyboard', bustype=e.BUS_USB, vendor=0x1209, product=0xecad) as ui:
        for code in codes:
            ui.write(e.EV_KEY,code,1); ui.syn(); time.sleep(.015)
            ui.write(e.EV_KEY,code,0); ui.syn(); time.sleep(.015)
def one(name):
    found=[r for r in named_rows() if r['name']==name]
    return found[0] if found else None
def ensure(condition,message):
    if not condition: raise RuntimeError(message)
def report(label, **fields):
    with (ROOT/'deep-input-log.jsonl').open('a') as f: f.write(json.dumps({'label':label,'at':time.time(),**fields},ensure_ascii=False)+'\n')
    print(json.dumps({'label':label,**fields},ensure_ascii=False),flush=True)

def main():
    original_clients=json.loads((ROOT/'clients-before.json').read_text())
    original_workspace=json.loads((ROOT/'workspace-before.json').read_text())
    original_cursor=json.loads((ROOT/'cursor-before.json').read_text())
    prior=(ROOT/'atspi-enabled-before.txt').read_text().lower(); prior_enabled='true' in prior
    if any(c.get('class')==CLASS for c in json.loads(command(['hyprctl','clients','-j']))): raise RuntimeError('pre-existing Workbench; abort')
    binary=REPO/'target/workbench-ui/debug/electrocad-workbench-prototype'
    launch_log=(ROOT/'extended-workbench.log').open('ab'); proc=None
    try:
        a11y(True)
        env=os.environ.copy(); env.pop('DISPLAY',None); env['XDG_SESSION_TYPE']='wayland'; env.setdefault('WAYLAND_DISPLAY','wayland-1')
        install_rule(1000,700)
        proc=subprocess.Popen([str(binary)],cwd=REPO,env=env,stdout=launch_log,stderr=subprocess.STDOUT)
        for _ in range(300):
            try: win=d.client(proc.pid)
            except StopIteration: win=None
            if win: break
            if proc.poll() is not None: raise RuntimeError(f'app exited {proc.returncode}')
            time.sleep(.1)
        ensure(win and win['size']==[1000,700] and not win['xwayland'],f'wrong app window: {win}')
        save('deep-initial-1000x700')
        # One built-in one-hour run, in the temporary default fixture.
        click('Run 1 hour'); time.sleep(8)
        d.click('Show Results view'); time.sleep(.3)
        save('deep-results-before-pinned-navigation-1000x700')
        before=[r for r in named_rows() if r['name'].startswith(('Sample 3600','Run energy ledger','Energy ledger entries','Numerical residual','Last sample'))]
        report('before-field-navigation',rows=before)
        # Keyboard activation from a focused pinned action. Check actual selected-radio focus.
        field=d.named('Show local conductor field preview')
        ensure(field.grab_focus(),'could not focus pinned Field action')
        time.sleep(.15)
        key('ENTER')
        time.sleep(.3)
        rows=named_rows()
        field_rows=[r for r in rows if r['role']=='radio button' and r['focused']]
        position=[r for r in rows if r['name'].startswith('Results scroll position:')]
        up=one('Scroll Results upward, unavailable') or one('Scroll Results upward')
        down=next((r for r in rows if r['name'].startswith('Scroll Results downward')),None)
        save('deep-field-keyboard-enter-1000x700')
        report('field-enter-key',focused_radios=field_rows,position=position,up=up,down=down,field_heading=one('ROUND-CONDUCTOR FIELD PREVIEW'))
        ensure(any(r['focused'] and r['selected'] for r in field_rows),'Enter did not focus the selected conductor radio')
        ensure(any(r['name']=='Results scroll position: middle' for r in position),'Field destination did not show middle position chip')
        # Exercise AT-SPI activation and position after its asynchronous scroll frame.
        d.click('Show local conductor field preview'); time.sleep(.4)
        rows=named_rows(); field_rows=[r for r in rows if r['role']=='radio button' and r['focused']]
        position=[r for r in rows if r['name'].startswith('Results scroll position:')]
        save('deep-field-atspi-click-1000x700')
        report('field-atspi-click',focused_radios=field_rows,position=position,up=next((r for r in rows if r['name'].startswith('Scroll Results upward')),None),down=next((r for r in rows if r['name'].startswith('Scroll Results downward')),None))
        ensure(any(r['focused'] and r['selected'] for r in field_rows),'AT-SPI Field action did not leave focus on selected radio')
        # Confirm click remains non-destructive: selected sample and cumulative ledger values survive navigation.
        after=[r for r in rows if r['name'].startswith(('Sample 3600','Run energy ledger','Energy ledger entries','Numerical residual','Last sample'))]
        ensure(any(r['name'].startswith('Sample 3600 of 3600') for r in after),'sample changed during Field navigation')
        # Pinned ledger and tolerance destinations; capture actual screen and accessibility nodes.
        click('Show cumulative energy ledger'); time.sleep(.35); save('deep-ledger-destination-1000x700')
        ledger_rows=[r for r in named_rows() if any(k in r['name'] for k in ('Run energy ledger','Energy ledger entries','Numerical residual','Battery chemical','Load energy','Wire stored heat'))]
        report('ledger-destination',rows=ledger_rows,position=[r for r in named_rows() if r['name'].startswith('Results scroll position:')])
        ensure(any(r['name']=='Run energy ledger' for r in ledger_rows),'Ledger destination did not expose ledger heading')
        click('Show energy residual tolerance assessment'); time.sleep(.35); save('deep-tolerance-destination-1000x700')
        tolerance_rows=[r for r in named_rows() if any(k in r['name'] for k in ('Residual tolerance assessment','Absolute tolerance','Relative tolerance','Apply energy residual tolerance','NO LIMIT'))]
        report('tolerance-destination',rows=tolerance_rows,position=[r for r in named_rows() if r['name'].startswith('Results scroll position:')])
        ensure(any(r['name']=='Absolute tolerance · J' for r in tolerance_rows),'Tolerance destination did not expose absolute tolerance entry')
        ensure(any(r['name'].startswith('Relative tolerance') for r in tolerance_rows),'Tolerance destination did not expose relative tolerance entry')
        # Keyboard navigation: Home returns to plots, End returns to ledger; position chip updates.
        key('HOME'); time.sleep(.3); save('deep-results-home-keyboard-1000x700')
        report('home-position',position=[r for r in named_rows() if r['name'].startswith('Results scroll position:')])
        key('END'); time.sleep(.4); save('deep-results-end-keyboard-1000x700')
        report('end-position',position=[r for r in named_rows() if r['name'].startswith('Results scroll position:')],rows=[r for r in named_rows() if any(k in r['name'] for k in ('Run energy ledger','Numerical residual','Absolute tolerance'))])
        # Wider viewport regression for Field and tolerance, then leave prior semantic state alone.
        d.resize(1256,756)
        save('deep-results-wide-before-field-1256x756')
        click('Show local conductor field preview'); time.sleep(.4); save('deep-field-atspi-click-1256x756')
        rows=named_rows(); field_rows=[r for r in rows if r['role']=='radio button' and r['focused']]
        ensure(any(r['focused'] and r['selected'] for r in field_rows),'wide Field action did not focus selected radio')
        click('Show energy residual tolerance assessment'); time.sleep(.4); save('deep-tolerance-destination-1256x756')
        rows=named_rows(); ensure(any(r['name']=='Absolute tolerance · J' for r in rows),'wide Tolerance destination did not reveal input')
        # Verify responsive UI while an intentionally long Run Until is active; cancel promptly.
        d.click('Show Viewport view')
        target=d.named('Absolute simulation target time in seconds')
        ensure(target.grab_focus(),'cannot focus target-time entry')
        key('CTRL+A'); type_digits('1000000000'); time.sleep(.1)
        start=one('Run Until')
        ensure(start and start['enabled'],'Run Until unavailable')
        d.click('Run Until'); time.sleep(.15)
        # Test navigation and UI tree responsiveness while background work is active.
        active_rows=named_rows()
        running=next((r for r in active_rows if any(x in r['name'].lower() for x in ('running','paused','simulation started'))),None)
        save('deep-long-run-active-1256x756')
        d.click('Show Results view'); time.sleep(.2)
        responsive_rows=named_rows()
        report('active-run-navigation',status=running,window=d.client(),results_tab=one('Show Results view'),design_tab=one('Show Design view'),sample=next((r for r in responsive_rows if r['name'].startswith('Sample ')),None))
        cancel=next((r for r in responsive_rows if r['name'].lower().startswith('cancel') and r['enabled']),None)
        if cancel:
            d.click(cancel['name']); time.sleep(.6)
            report('active-run-cancelled',status=[r for r in named_rows() if r['name'].startswith(('Simulation cancelled','Run cancelled','Simulation failed','Simulation complete'))])
        else:
            report('active-run-cancel-unavailable',visible_buttons=[r for r in responsive_rows if r['role']=='button' and r['enabled'] and any(x in r['name'].lower() for x in ('cancel','pause','resume'))])
    finally:
        if proc is not None and proc.poll() is None:
            proc.terminate()
            try: proc.wait(timeout=5)
            except subprocess.TimeoutExpired: proc.kill(); proc.wait(timeout=5)
        launch_log.close()
        try: d.hypr('if ElectroCADRound54Rule then ElectroCADRound54Rule:set_enabled(false) end')
        except Exception as exc: print(f'window-rule cleanup warning: {exc}',file=sys.stderr)
        try:
            cur=original_cursor; d.hypr(f"hl.dispatch(hl.dsp.cursor.move({{x={cur['x']},y={cur['y']}}}))")
            d.hypr(f'hl.dispatch(hl.dsp.focus({{workspace={json.dumps(str(original_workspace.get("name","1")))}}}))')
            original_focus=next((x for x in original_clients if x.get('focusHistoryID')==0),None)
            if original_focus: subprocess.run(['hyprctl','dispatch','focuswindow',f"address:{original_focus['address']}"],check=False,capture_output=True,text=True)
        except Exception as exc: print(f'desktop restore warning: {exc}',file=sys.stderr)
        a11y(prior_enabled)
        for name,cmd in [('clients-after-extended.json',['hyprctl','clients','-j']),('workspace-after-extended.json',['hyprctl','activeworkspace','-j']),('cursor-after-extended.json',['hyprctl','cursorpos','-j']),('monitors-after-extended.json',['hyprctl','monitors','-j'])]:
            (ROOT/name).write_text(command(cmd)+'\n')
        (ROOT/'atspi-enabled-after-extended.txt').write_text(command(['gdbus','call','--session','--dest','org.a11y.Bus','--object-path','/org/a11y/bus','--method','org.freedesktop.DBus.Properties.Get','org.a11y.Status','IsEnabled'])+'\n')
        (ROOT/'screen-reader-after-extended.txt').write_text(command(['gsettings','get','org.gnome.desktop.a11y.applications','screen-reader-enabled'])+'\n')
        (ROOT/'toolkit-accessibility-after-extended.txt').write_text(command(['gsettings','get','org.gnome.desktop.interface','toolkit-accessibility'])+'\n')

if __name__=='__main__': main()
