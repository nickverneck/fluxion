#!/usr/bin/env python3
import datetime, json, subprocess, time
from pathlib import Path
OUT=Path(__file__).resolve().parent
WINDOW='address:0x556bfafb14f0'
ORIGIN=(100,100)
LOG=OUT/'input-log.txt'

def log(s):
    with LOG.open('a') as f: f.write(datetime.datetime.now().astimezone().isoformat(timespec='milliseconds')+' '+s+'\n')

def lua(code,label):
    log('hyprctl eval '+label+': '+code)
    p=subprocess.run(['hyprctl','eval',code],text=True,capture_output=True)
    out=(p.stdout+p.stderr).strip()
    log('  result='+out)
    if p.returncode or p.stdout.strip()!='ok': raise RuntimeError(out)

def move(x,y,label='pointer move'):
    lua(f'hl.dispatch(hl.dsp.cursor.move({{x={x},y={y}}}))',f'{label} global ({x},{y})')
    time.sleep(.12)

def click(x,y,label='left click'):
    move(x,y,label+' target')
    lua(f'hl.dispatch(hl.dsp.send_key_state({{window="{WINDOW}",key="mouse:272",state="down",mods=""}}))',label+' down')
    time.sleep(.12)
    lua(f'hl.dispatch(hl.dsp.send_key_state({{window="{WINDOW}",key="mouse:272",state="up",mods=""}}))',label+' up')
    time.sleep(.35)

def key(k,mods='',label=None):
    lua('hl.dispatch(hl.dsp.send_shortcut({window="'+WINDOW+'",key='+json.dumps(k)+',mods='+json.dumps(mods)+'}))',label or f'key {mods}+{k}')
    time.sleep(.10)

def type_text(s):
    for ch in s:
        if ch==' ': key('space')
        elif ch=='/': key('slash')
        elif ch=='.': key('period')
        elif ch=='-': key('minus')
        elif ch=='_': key('minus','SHIFT')
        elif ch.isupper(): key(ch.lower(),'SHIFT')
        else: key(ch)

def capture(name,w=1000,h=700):
    x,y=ORIGIN
    p=OUT/name
    subprocess.run(['grim','-g',f'{x},{y} {w}x{h}',str(p)],check=True)
    log(f'screenshot {name} client global {x},{y} size {w}x{h}')
    return p

def resize(w,h):
    lua(f'hl.dispatch(hl.dsp.window.resize({{window="{WINDOW}",x={w},y={h},relative=false}}))',f'resize {w}x{h}')
    lua(f'hl.dispatch(hl.dsp.window.move({{window="{WINDOW}",x=100,y=100,relative=false}}))','move to 100,100')
    time.sleep(.7)
    c=client()
    if c['size'] != [w,h] or c['at'] != [100,100]: raise RuntimeError(f'window geometry mismatch {c}')
    log(f'verified client geometry {c["at"]} {c["size"]}')

def client():
    cs=json.loads(subprocess.check_output(['hyprctl','clients','-j'],text=True))
    return next(c for c in cs if c['address']=='0x556bfafb14f0')

if __name__=='__main__':
    import sys
    cmd=sys.argv[1]
    if cmd=='capture': capture(sys.argv[2],int(sys.argv[3]),int(sys.argv[4]))
    elif cmd=='click': click(int(sys.argv[2]),int(sys.argv[3]),' '.join(sys.argv[4:]))
    elif cmd=='key': key(sys.argv[2],sys.argv[3] if len(sys.argv)>3 else '')
    elif cmd=='resize': resize(int(sys.argv[2]),int(sys.argv[3]))
    elif cmd=='type': type_text(sys.argv[2])
    elif cmd=='info': print(json.dumps(client(),indent=2))
