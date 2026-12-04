#!/usr/bin/python3
import gi, subprocess, json, time
from pathlib import Path
gi.require_version('Atspi','2.0')
from gi.repository import Atspi
Atspi.init();subprocess.run(['gdbus','call','--session','--dest','org.a11y.Bus','--object-path','/org/a11y/bus','--method','org.freedesktop.DBus.Properties.Set','org.a11y.Status','IsEnabled','<true>'],stdout=subprocess.DEVNULL,check=True)
def walk(n):
 yield n
 for i in range(n.get_child_count()):
  c=n.get_child_at_index(i)
  if c: yield from walk(c)
def find(name):
 d=Atspi.get_desktop(0)
 for i in range(d.get_child_count()):
  a=d.get_child_at_index(i)
  if a and a.get_name()=='electrocad-workbench-prototype':
   for n in walk(a):
    if n.get_name()==name:return n
 raise RuntimeError(name)
button=find('Scroll Results downward'); before=button.get_n_actions();ok=before>0 and button.do_action(0);time.sleep(.6)
app=find('electrocad-workbench-prototype')
items=[]
for n in walk(app):
 name=n.get_name() or ''
 if name.startswith('Results scroll') or 'Wire temp chart.' in name or name.startswith('Wire temp chart,'):
  items.append({'name':name,'role':n.get_role_name()})
window=next(c for c in json.loads(subprocess.check_output(['hyprctl','clients','-j'],text=True)) if c['address']=='0x55a37f549440')
p=subprocess.run(['grim','-g',f"{window['at'][0]},{window['at'][1]} {window['size'][0]}x{window['size'][1]}",'/home/nick/dev/fluxion/docs/ux-evidence/chart-cache-wayland-2026-12-04/chart-12ohm-details-1000x700-scrolled.png'],check=True)
print(json.dumps({'action':'scroll-results-down-once','button_action_count':before,'action_ok':bool(ok),'items':items,'window':{'at':window['at'],'size':window['size']},'screenshot':'chart-12ohm-details-1000x700-scrolled.png'},ensure_ascii=False))
subprocess.run(['gdbus','call','--session','--dest','org.a11y.bus','--object-path','/org/a11y/bus','--method','org.freedesktop.DBus.Properties.Set','org.a11y.Status','IsEnabled','<false>'],stdout=subprocess.DEVNULL)
