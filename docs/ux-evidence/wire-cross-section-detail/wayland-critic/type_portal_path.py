#!/usr/bin/env python3
import datetime, json, subprocess, sys, time
from pathlib import Path
OUT=Path(__file__).resolve().parent
path=sys.argv[1]
client=next(c for c in json.loads(subprocess.check_output(['hyprctl','-j','clients'],text=True)) if c.get('class')=='xdg-desktop-portal-gtk')
window='address:'+client['address']
def key(name,mods=''):
 code='hl.dispatch(hl.dsp.send_shortcut({window='+json.dumps(window)+',key='+json.dumps(name)+',mods='+json.dumps(mods)+'}))'
 out=subprocess.check_output(['hyprctl','eval',code],text=True).strip()
 if out!='ok': raise RuntimeError(out)
 time.sleep(.075)
key('a','CTRL')
for c in path:
 name={'/':'slash','.':'period','-':'minus'}.get(c,c)
 key(name)
key('enter')
with (OUT/'input-log.jsonl').open('a',encoding='utf-8') as f:
 f.write(json.dumps({'at':datetime.datetime.now().astimezone().isoformat(timespec='milliseconds'),'event':'typed-portal-location','path':path,'count':len(path),'portal_window':client},ensure_ascii=False)+'\n')
