#!/usr/bin/env python3
import json, os, signal, subprocess, time
from pathlib import Path
OUT=Path(__file__).resolve().parent

def run(args,check=True):
    return subprocess.run(args,text=True,capture_output=True,check=check).stdout.strip()
# Close only the Workbench process started by launch_review.py; never touch an
# earlier client. Its identity was checked before launch and its PID is logged.
try: pid=int((OUT/'pid.txt').read_text().strip())
except Exception: pid=None
if pid:
    clients=json.loads(run(['hyprctl','-j','clients']))
    window=next((c for c in clients if c.get('pid')==pid and c.get('class')=='com.electrocad.workbench'),None)
    if window:
        addr='address:'+window['address']
        close='hl.dispatch(hl.dsp.closewindow({window='+json.dumps(addr)+'}))'
        print('Workbench close:',run(['hyprctl','eval',close],check=False))
    for _ in range(80):
        clients=json.loads(run(['hyprctl','-j','clients']))
        if not any(c.get('pid')==pid for c in clients): break
        time.sleep(.1)
    else:
        try: os.kill(pid,signal.SIGTERM)
        except ProcessLookupError: pass
        for _ in range(40):
            try: os.kill(pid,0)
            except ProcessLookupError: break
            time.sleep(.1)
        else:
            try: os.kill(pid,signal.SIGKILL)
            except ProcessLookupError: pass
# Remove temporary session-local rule and restore the original workspace/cursor.
before=json.loads((OUT/'before.json').read_text())
xy=[int(v.strip()) for v in before['cursor'].split(',')]
code='''if ElectroCADMagneticInferenceRule then ElectroCADMagneticInferenceRule:set_enabled(false) end\nhl.dispatch(hl.dsp.focus({workspace="1"}))\nhl.dispatch(hl.dsp.cursor.move({x=%d,y=%d}))'''%(xy[0],xy[1])
print('Hyprland cleanup:',run(['hyprctl','eval',code],check=False))
# Restore exact baseline accessibility preferences and AT-SPI bus state.
run(['gsettings','set','org.gnome.desktop.interface','toolkit-accessibility',before['toolkit_accessibility']])
run(['gsettings','set','org.gnome.desktop.a11y.applications','screen-reader-enabled',before['screen_reader']])
atspi_flag='<true>' if '<true>' in before['atspi_enabled'] else '<false>'
run(['gdbus','call','--session','--dest','org.a11y.Bus','--object-path','/org/a11y/bus','--method','org.freedesktop.DBus.Properties.Set','org.a11y.Status','IsEnabled',atspi_flag])
print('Restored toolkit accessibility, screen-reader preference, AT-SPI, workspace, and cursor.')
