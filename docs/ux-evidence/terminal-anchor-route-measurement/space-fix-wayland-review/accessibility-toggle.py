#!/usr/bin/env python3
"""Record and temporarily enable/restore session accessibility state."""
import json, subprocess, sys
from pathlib import Path
OUT=Path(__file__).resolve().parent

def output(cmd): return subprocess.check_output(cmd,text=True).strip()
def state():
    return {
        'atspi_enabled': output(['gdbus','call','--session','--dest','org.a11y.Bus','--object-path','/org/a11y/bus','--method','org.freedesktop.DBus.Properties.Get','org.a11y.Status','IsEnabled']),
        'toolkit_accessibility': output(['gsettings','get','org.gnome.desktop.interface','toolkit-accessibility']),
        'screen_reader_enabled': output(['gsettings','get','org.gnome.desktop.a11y.applications','screen-reader-enabled']),
    }

def set_atspi(value):
    subprocess.run(['gdbus','call','--session','--dest','org.a11y.Bus','--object-path','/org/a11y/bus','--method','org.freedesktop.DBus.Properties.Set','org.a11y.Status','IsEnabled',f'<{str(value).lower()}>'],check=True,stdout=subprocess.DEVNULL)

def main():
    action=sys.argv[1]
    if action=='enable':
        before=state(); (OUT/'accessibility-before.json').write_text(json.dumps(before,indent=2)+'\n')
        subprocess.run(['gsettings','set','org.gnome.desktop.interface','toolkit-accessibility','true'],check=True)
        set_atspi(True)
    elif action=='restore':
        saved=json.loads((OUT/'accessibility-before.json').read_text())
        subprocess.run(['gsettings','set','org.gnome.desktop.interface','toolkit-accessibility',saved['toolkit_accessibility']],check=True)
        set_atspi(saved['atspi_enabled'].endswith('true>,)'))
    after=state(); (OUT/f'accessibility-{action}.json').write_text(json.dumps(after,indent=2)+'\n')
    print(json.dumps(after))
if __name__=='__main__':main()
