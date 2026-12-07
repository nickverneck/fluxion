#!/usr/bin/env python3
import json, subprocess, sys, time
from pathlib import Path
sys.path.insert(0,str(Path(__file__).parent))
import critic_driver as d
values=sys.argv[1:4]
if len(values)!=3: raise SystemExit('expected X Y Z values')
keys=[]
for value in values:
  name={'0':'0','1':'1','2':'2','3':'3','4':'4','5':'5','6':'6','7':'7','8':'8','9':'9','.':'period','-':'minus'}
  for c in value:
    if c not in name: raise SystemExit('unsupported test digit: '+c)
    keys.append(name[c])
for axis,value in zip('XYZ',values):
  target=f'Magnetic-field probe {axis} coordinate'
  node=d.find(target)
  a=node.get_action_iface()
  if a.get_n_actions()<1 or not a.do_action(0): raise RuntimeError('could not focus '+target)
  time.sleep(.1)
  d.key('a','CTRL')
  for char in value:
    d.key({'/':'slash','.':'period','-':'minus'}.get(char,char))
  d.log('probe-coordinate-set',axis=axis,value=value)
