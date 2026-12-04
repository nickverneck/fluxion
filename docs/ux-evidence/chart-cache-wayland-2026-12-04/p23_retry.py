#!/usr/bin/python3
import json,subprocess,time,threading
from pathlib import Path
import gi

gi.require_version('Atspi','2.0')
from gi.repository import Atspi,GLib
ROOT=Path('/home/nick/dev/fluxion/docs/ux-evidence/chart-cache-wayland-2026-12-04')
WINDOW='address:0x55a37f549440'; APP='electrocad-workbench-prototype'
def mono():return time.monotonic_ns()
def log(x):print(json.dumps(x,ensure_ascii=False),flush=True)
def walk(n):
 yield n
 for i in range(n.get_child_count()):
  c=n.get_child_at_index(i)
  if c:yield from walk(c)
def app_node():
 d=Atspi.get_desktop(0)
 for i in range(d.get_child_count()):
  a=d.get_child_at_index(i)
  if a and a.get_name()==APP:return a
 raise RuntimeError('app absent')
def nodes():return list(walk(app_node()))
def find(name):
 for n in nodes():
  if n.get_name()==name:return n
 raise RuntimeError('missing '+name)
def prefix(name):
 for n in nodes():
  if (n.get_name() or '').startswith(name):return n
 raise RuntimeError('missing prefix '+name)
def value(n):
 try:return Atspi.Text.get_text(n,0,-1)
 except:return None
def send(key,mods=''):
 cmd='hl.dispatch(hl.dsp.send_shortcut({window="'+WINDOW+'",mods='+json.dumps(mods)+',key='+json.dumps(key)+'}))'
 result=subprocess.check_output(['hyprctl','eval',cmd],text=True).strip()
 if result!='ok':raise RuntimeError(result)
def labels():
 out=[]
 for n in nodes():
  name=n.get_name() or ''
  if not name:continue
  row={'name':name,'role':n.get_role_name(),'focused':n.get_state_set().contains(Atspi.StateType.FOCUSED),'showing':n.get_state_set().contains(Atspi.StateType.SHOWING),'selected':n.get_state_set().contains(Atspi.StateType.SELECTED)}
  if n.get_role_name()=='entry':row['value']=value(n)
  try:
   d=n.get_description()
   if d:row['description']=d
  except:pass
  out.append(row)
 return out
def click(n):
 node=find(n) if isinstance(n,str) else n
 actions=node.get_n_actions(); ok=actions>0 and node.do_action(0)
 log({'action':'click','name':node.get_name(),'actions':actions,'ok':bool(ok),'at_ns':mono()})
 return bool(ok)
def set_entry(name,raw):
 n=find(name); focused=n.grab_focus(); log({'action':'focus-entry','name':name,'ok':bool(focused),'before':value(n),'at_ns':mono()})
 if not focused:raise RuntimeError('could not focus '+name)
 time.sleep(.4);send('a','CTRL');time.sleep(.3)
 for i,ch in enumerate(raw,1):
  send(ch);time.sleep(.3)
  partial=value(n)
  log({'action':'entry-character','name':name,'character':ch,'partial':partial,'expected_prefix':raw[:i],'at_ns':mono()})
 actual=value(n)
 if actual!=raw:
  log({'action':'entry-retry','name':name,'actual':actual,'expected':raw,'at_ns':mono()})
  send('a','CTRL');time.sleep(.4)
  for ch in raw:
   send(ch);time.sleep(.4)
  actual=value(n)
 log({'action':'entry-value','name':name,'expected':raw,'actual':actual,'at_ns':mono()})
 if actual!=raw:raise RuntimeError(f'entry mismatch {name}: {actual!r} != {raw!r}')
def wait_complete(target):
 start=mono();deadline=time.monotonic()+20
 sample_prefix=f'Sample {target} of {target}';status_expected=f'Complete · reached t = {target:.3f} s'
 while time.monotonic()<deadline:
  r=labels()
  sample=next((x['name'] for x in r if x['name'].startswith(sample_prefix)),None)
  status=next((x['name'] for x in r if x['name']==status_expected),None)
  if sample and status:
   log({'action':'simulation-complete','sample':sample,'status':status,'elapsed_ms':(mono()-start)/1e6,'at_ns':mono()});return
  time.sleep(.1)
 raise TimeoutError('3 s simulation not complete')
def capture(prefix_name,w,h):
 data=labels();chart=next((x for x in data if x['name'].startswith('Wire temp chart,')),None)
 relevant=[x for x in data if any(k in x['name'] for k in ['Wire temp','25.007','25.015','25.023','25.006','25.022']) or 'Displayed Y axis range' in x.get('description','')]
 path=ROOT/f'{prefix_name}.png';subprocess.run(['grim','-g',f'100,100 {w}x{h}',str(path)],check=True)
 cl=next(x for x in json.loads(subprocess.check_output(['hyprctl','clients','-j'],text=True)) if x['address']==WINDOW.replace('address:',''))
 log({'action':'chart-state','label':prefix_name,'chart_accessible_name':chart,'relevant_accessible_text':relevant,'window':{'workspace':cl['workspace'],'size':cl['size'],'at':cl['at']},'screenshot':str(path),'at_ns':mono()})
 return data

def main():
 Atspi.init();listener=Atspi.EventListener.new(lambda e,d=None:None,None);registered=listener.register('object:state-changed:focused')
 subprocess.run(['gdbus','call','--session','--dest','org.a11y.Bus','--object-path','/org/a11y/bus','--method','org.freedesktop.DBus.Properties.Set','org.a11y.Status','IsEnabled','<true>'],check=True,stdout=subprocess.DEVNULL)
 loop=GLib.MainLoop();threading.Thread(target=loop.run,daemon=True).start();time.sleep(.4)
 log({'action':'session-start','listener':bool(registered),'at_ns':mono(),'labels':labels()})
 # Verify the tree item action in a visible-row state, distinguishing it from
 # the earlier offscreen action that returned success but left Battery selected.
 click('Select Battery');time.sleep(.5)
 battery=next((x for x in labels() if x['name']=='Battery capacity in amp-hours'),None)
 load_item=find('Load: 24.00 Ω resistive')
 focus_ok=load_item.grab_focus();time.sleep(.5)
 visible_state={'focused':load_item.get_state_set().contains(Atspi.StateType.FOCUSED),'showing':load_item.get_state_set().contains(Atspi.StateType.SHOWING)}
 subprocess.run(['grim','-g','100,100 1256x756',str(ROOT/'visible-load-focused-before-action.png')],check=True)
 action_ok=click(load_item);time.sleep(.5)
 after_visible_click=labels()
 log({'action':'visible-load-action-check','battery_property_before':battery,'load_row_state':visible_state,'action_ok':action_ok,'load_property_after':next((x for x in after_visible_click if x['name']=='Load resistance in ohms'),None),'battery_property_after':next((x for x in after_visible_click if x['name']=='Battery capacity in amp-hours'),None),'at_ns':mono()})
 # If the accessible click did not change the selected role, use the verified
 # focus + Return route and record it separately to continue the value test.
 if not any(x['name']=='Load resistance in ohms' for x in after_visible_click):
  load_item=find('Load: 24.00 Ω resistive');load_item.grab_focus();time.sleep(.3);send('Return');time.sleep(.7)
  log({'action':'load-enter-selection','load_property':next((x for x in labels() if x['name']=='Load resistance in ohms'),None),'at_ns':mono()})
 set_entry('Load resistance in ohms','12')
 click('Apply load resistance');time.sleep(.5)
 log({'action':'load-applied-unsaved','labels':[x for x in labels() if x['name'].startswith(('Load resistance','Apply load','Load resistance updated','Absolute simulation target','Run Until'))],'at_ns':mono()})
 set_entry('Absolute simulation target time in seconds','3')
 click('Run Until');wait_complete(3);time.sleep(.3)
 results=find('Show Results view')
 if not results.get_state_set().contains(Atspi.StateType.SELECTED):click(results)
 time.sleep(.8);capture('chart-12ohm-1256x756',1256,756)
 details=[x for x in labels() if x['name'].startswith('Show exact data details for Wire temp chart')]
 if details:
  click(details[0]);time.sleep(.5)
  log({'action':'expanded-details-1256x756','wire_chart':next((x for x in labels() if x['name'].startswith('Wire temp chart,')),None),'detail_labels':[x for x in labels() if 'Wire temp' in x['name'] or '25.006' in x.get('description','') or '25.023' in x.get('description','') or 'Displayed Y axis range' in x.get('description','')],'at_ns':mono()})
 command='hl.dispatch(hl.dsp.window.resize({window="'+WINDOW+'",x=1000,y=700,relative=false}))';subprocess.check_output(['hyprctl','eval',command],text=True);time.sleep(1.2)
 capture('chart-12ohm-1000x700',1000,700)
 subprocess.run(['gdbus','call','--session','--dest','org.a11y.bus','--object-path','/org/a11y/bus','--method','org.freedesktop.DBus.Properties.Set','org.a11y.Status','IsEnabled','<false>'],stdout=subprocess.DEVNULL)
 listener.deregister('object:state-changed:focused');loop.quit()
 log({'action':'session-end','at_ns':mono(),'window_size':next(x for x in json.loads(subprocess.check_output(['hyprctl','clients','-j'],text=True)) if x['address']==WINDOW.replace('address:',''))['size'],'atspi_enabled':subprocess.check_output(['gdbus','call','--session','--dest','org.a11y.Bus','--object-path','/org/a11y/bus','--method','org.freedesktop.DBus.Properties.Get','org.a11y.Status','IsEnabled'],text=True).strip()})
if __name__=='__main__':main()
