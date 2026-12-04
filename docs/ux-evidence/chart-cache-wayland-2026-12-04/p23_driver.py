#!/usr/bin/python3
import json
import subprocess
import time
from pathlib import Path
import gi

gi.require_version('Atspi', '2.0')
from gi.repository import Atspi, GLib

ROOT=Path('/home/nick/dev/fluxion/docs/ux-evidence/chart-cache-wayland-2026-12-04')
WINDOW='address:0x55a37f549440'
APP='electrocad-workbench-prototype'

def mono(): return time.monotonic_ns()
def log(x): print(json.dumps(x,ensure_ascii=False),flush=True)
def walk(n):
 yield n
 for i in range(n.get_child_count()):
  c=n.get_child_at_index(i)
  if c: yield from walk(c)
def app_node():
 d=Atspi.get_desktop(0)
 for i in range(d.get_child_count()):
  a=d.get_child_at_index(i)
  if a and a.get_name()==APP:return a
 raise RuntimeError('AT-SPI app absent')
def nodes():return list(walk(app_node()))
def find(name):
 for n in nodes():
  if n.get_name()==name:return n
 raise RuntimeError(f'missing exact name {name!r}')
def prefix(name):
 for n in nodes():
  if (n.get_name() or '').startswith(name):return n
 raise RuntimeError(f'missing prefix {name!r}')
def value(n):
 try:return Atspi.Text.get_text(n,0,-1)
 except:return None
def send(key,mods=''):
 cmd='hl.dispatch(hl.dsp.send_shortcut({window="'+WINDOW+'",mods='+json.dumps(mods)+',key='+json.dumps(key)+'}))'
 result=subprocess.check_output(['hyprctl','eval',cmd],text=True).strip()
 if result!='ok':raise RuntimeError(result)
def set_entry(name,raw):
 n=find(name); ok=n.grab_focus(); log({'action':'focus-entry','name':name,'ok':bool(ok),'before':value(n),'at_ns':mono()})
 if not ok:raise RuntimeError('focus failed '+name)
 time.sleep(.2); send('a','CTRL'); time.sleep(.08)
 for ch in raw:send(ch);time.sleep(.08)
 actual=value(n);log({'action':'entry','name':name,'expected':raw,'actual':actual,'at_ns':mono()})
 if actual!=raw:raise RuntimeError(f'entry mismatch {name}: {actual!r}')
def click(name):
 n=find(name); actions=n.get_n_actions(); ok=actions>0 and n.do_action(0)
 log({'action':'click','name':name,'actions':actions,'ok':bool(ok),'at_ns':mono()})
 if not ok:raise RuntimeError('click failed '+name)
def rows():
 out=[]
 for n in nodes():
  name=n.get_name() or ''; role=n.get_role_name()
  if name:
   row={'name':name,'role':role,'focused':n.get_state_set().contains(Atspi.StateType.FOCUSED),'selected':n.get_state_set().contains(Atspi.StateType.SELECTED)}
   if role=='entry':row['value']=value(n)
   try:
    desc=n.get_description()
    if desc:row['description']=desc
   except:pass
   try:
    txt=Atspi.Text.get_text(n,0,-1)
    if txt and txt!=name:row['text']=txt
   except:pass
   out.append(row)
 return out
def wait_complete():
 start=mono(); limit=time.monotonic()+15
 while time.monotonic()<limit:
  r=rows(); sample=next((x['name'] for x in r if x['name'].startswith('Sample 3 of 3')),None); status=next((x['name'] for x in r if x['name']=='Complete · reached t = 3.000 s'),None)
  if sample and status:
   log({'action':'complete','sample':sample,'status':status,'elapsed_ms':(mono()-start)/1e6,'at_ns':mono()});return
  time.sleep(.1)
 raise TimeoutError('3s run did not complete')
def capture(label,width,height):
 r=rows()
 chart=next((x for x in r if x['name'].startswith('Wire temp chart,')),None)
 summary=[x for x in r if x['name'].startswith(('Y*','Y range','Displayed Y'))]
 path=ROOT/f'{label}.png'
 subprocess.run(['grim','-g',f'100,100 {width}x{height}',str(path)],check=True)
 log({'action':'chart-state','label':label,'window':client(),'chart':chart,'summary_nodes':summary,'axis_labels':[x for x in r if any(t in x['name'] for t in ('25.007','25.015','25.023','25.006','25.022'))],'related': [x for x in r if 'Wire temp' in x['name'] or 'temperature' in x.get('description','').lower() or 'Displayed Y axis range' in x.get('description','')],'screenshot':str(path),'at_ns':mono()})
 return r
def client():
 c=next(x for x in json.loads(subprocess.check_output(['hyprctl','clients','-j'],text=True)) if x['address']==WINDOW.replace('address:',''))
 return {'workspace':c['workspace'],'size':c['size'],'at':c['at'],'floating':c['floating']}
def main():
 Atspi.init()
 listener=Atspi.EventListener.new(lambda ev,data=None: None,None); registered=listener.register('object:state-changed:focused')
 subprocess.run(['gdbus','call','--session','--dest','org.a11y.Bus','--object-path','/org/a11y/bus','--method','org.freedesktop.DBus.Properties.Set','org.a11y.Status','IsEnabled','<true>'],check=True,stdout=subprocess.DEVNULL)
 loop=GLib.MainLoop(); import threading; threading.Thread(target=loop.run,daemon=True).start(); time.sleep(.3)
 log({'action':'session-start','listener':bool(registered),'window':client(),'at_ns':mono(),'labels':rows()})
 # Load is already visibly selected after focus + Return; allow properties to settle.
 load_item=find('Load: 24.00 Ω resistive')
 log({'action':'selected-load','focused':load_item.get_state_set().contains(Atspi.StateType.FOCUSED),'state':load_item.get_state_set().get_states(),'window':client(),'at_ns':mono()})
 time.sleep(.3)
 set_entry('Load resistance in ohms','12')
 click('Apply load resistance')
 time.sleep(.5)
 log({'action':'load-applied-unsaved','labels':rows(),'at_ns':mono()})
 set_entry('Absolute simulation target time in seconds','3')
 click('Run Until')
 wait_complete()
 time.sleep(.3)
 results=find('Show Results view')
 selected=results.get_state_set().contains(Atspi.StateType.SELECTED)
 if not selected:click('Show Results view')
 time.sleep(.8)
 capture('chart-12ohm-1256x756',1256,756)
 detail_names=[x['name'] for x in rows() if x['name'].startswith('Show exact data details for Wire temp chart')]
 if detail_names:
  click(detail_names[0]);time.sleep(.4)
  expanded=rows()
  log({'action':'expanded-details-1256x756','wire_chart':next((x for x in expanded if x['name'].startswith('Wire temp chart,')),None),'related': [x for x in expanded if 'Wire temp' in x['name'] or 'Displayed Y axis range' in x.get('description','') or '25.006' in x.get('description','') or '25.023' in x.get('description','')],'at_ns':mono()})
 command='hl.dispatch(hl.dsp.window.resize({window="'+WINDOW+'",x=1000,y=700,relative=false}))'
 subprocess.check_output(['hyprctl','eval',command],text=True)
 time.sleep(1.1)
 capture('chart-12ohm-1000x700',1000,700)
 subprocess.run(['gdbus','call','--session','--dest','org.a11y.Bus','--object-path','/org/a11y/bus','--method','org.freedesktop.DBus.Properties.Set','org.a11y.Status','IsEnabled','<false>'],stdout=subprocess.DEVNULL)
 listener.deregister('object:state-changed:focused');loop.quit()
 log({'action':'session-end','window':client(),'enabled':subprocess.check_output(['gdbus','call','--session','--dest','org.a11y.Bus','--object-path','/org/a11y/bus','--method','org.freedesktop.DBus.Properties.Get','org.a11y.Status','IsEnabled'],text=True).strip(),'at_ns':mono()})
if __name__=='__main__':main()
