#!/usr/bin/env python3
import hashlib, json, os, subprocess, sys
from pathlib import Path
OUT = Path(__file__).resolve().parent
label = sys.argv[1]
def run(args):
    return subprocess.run(args, text=True, capture_output=True, check=True).stdout.strip()
def cmd_json(args): return json.loads(run(args))
state = {
    'label': label,
    'session': {k: os.environ.get(k) for k in ['XDG_SESSION_TYPE','WAYLAND_DISPLAY','DISPLAY']},
    'hyprland_version': run(['hyprctl','version']),
    'monitors': cmd_json(['hyprctl','-j','monitors']),
    'workspaces': cmd_json(['hyprctl','-j','workspaces']),
    'clients': cmd_json(['hyprctl','-j','clients']),
    'cursor': run(['hyprctl','cursorpos']),
    'toolkit_accessibility': run(['gsettings','get','org.gnome.desktop.interface','toolkit-accessibility']),
    'screen_reader': run(['gsettings','get','org.gnome.desktop.a11y.applications','screen-reader-enabled']),
    'atspi_enabled': run(['gdbus','call','--session','--dest','org.a11y.Bus','--object-path','/org/a11y/bus','--method','org.freedesktop.DBus.Properties.Get','org.a11y.Status','IsEnabled']),
}
conf = Path.home()/'.config/hypr/hyprland.conf'
state['hyprland_config_sha256'] = hashlib.sha256(conf.read_bytes()).hexdigest() if conf.exists() else None
(OUT/f'{label}.json').write_text(json.dumps(state,indent=2,ensure_ascii=False)+'\n')
print(json.dumps({k:state[k] for k in ['label','session','cursor','toolkit_accessibility','screen_reader','atspi_enabled','hyprland_config_sha256']},indent=2))
print('client classes:', [c.get('class') for c in state['clients']])
