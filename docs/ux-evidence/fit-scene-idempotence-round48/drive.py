#!/usr/bin/env python3
import datetime
import json
import subprocess
import time
from pathlib import Path

OUT=Path(__file__).resolve().parent
WINDOW='address:0x556bfb05b960'
LOG=OUT/'input-log.txt'
ORIGIN=(100,100)

def log(message):
    with LOG.open('a',encoding='utf-8') as f:
        f.write(datetime.datetime.now().astimezone().isoformat(timespec='milliseconds')+' '+message+'\n')

def lua(code,label):
    log(f'{label}: {code}')
    result=subprocess.run(['hyprctl','eval',code],capture_output=True,text=True)
    output=(result.stdout+result.stderr).strip()
    log(f'  result={output}')
    if result.returncode or output!='ok': raise RuntimeError(output)

def move(x,y,label='pointer move'):
    lua(f'hl.dispatch(hl.dsp.cursor.move({{x={x},y={y}}}))',f'{label} to ({x},{y})')
    time.sleep(.12)

def click(x,y,label='left click'):
    move(x,y,label+' target')
    lua(f'hl.dispatch(hl.dsp.send_key_state({{window="{WINDOW}",key="mouse:272",state="down",mods=""}}))',label+' down')
    time.sleep(.12)
    lua(f'hl.dispatch(hl.dsp.send_key_state({{window="{WINDOW}",key="mouse:272",state="up",mods=""}}))',label+' up')
    time.sleep(.45)

def key(name,mods='',label=None):
    lua('hl.dispatch(hl.dsp.send_shortcut({window="'+WINDOW+'",key='+json.dumps(name)+',mods='+json.dumps(mods)+'}))',label or f'key {mods}+{name}')
    time.sleep(.12)

def type_text(value):
    for ch in value:
        if ch=='/': key('slash')
        elif ch=='.': key('period')
        elif ch=='-': key('minus')
        elif ch.isupper(): key(ch.lower(),'SHIFT')
        elif ch.isalnum(): key(ch.lower() if ch.isalpha() else ch)
        else: raise ValueError(ch)

def resize(width,height):
    lua(f'hl.dispatch(hl.dsp.window.resize({{window="{WINDOW}",x={width},y={height},relative=false}}))',f'resize client to {width}x{height}')
    lua(f'hl.dispatch(hl.dsp.window.move({{window="{WINDOW}",x={ORIGIN[0]},y={ORIGIN[1]},relative=false}}))','move client to (100,100)')
    time.sleep(1.2)
    client=app_client()
    if client['size']!=[width,height] or client['at']!=list(ORIGIN): raise RuntimeError(f'geometry mismatch: {client}')
    log(f'verified client: origin={client["at"]}, size={client["size"]}, xwayland={client["xwayland"]}')

def app_client():
    clients=json.loads(subprocess.check_output(['hyprctl','clients','-j'],text=True))
    return next(c for c in clients if c['address']==WINDOW.removeprefix('address:'))

def capture(name,width,height):
    x,y=ORIGIN
    path=OUT/name
    subprocess.run(['grim','-g',f'{x},{y} {width}x{height}',str(path)],check=True)
    log(f'captured {name}, logical client crop={width}x{height}, origin={x},{y}')

if __name__=='__main__':
    import sys
    op=sys.argv[1]
    if op=='click': click(int(sys.argv[2]),int(sys.argv[3]),' '.join(sys.argv[4:]))
    elif op=='key': key(sys.argv[2],sys.argv[3] if len(sys.argv)>3 else '')
    elif op=='type': type_text(sys.argv[2])
    elif op=='resize': resize(int(sys.argv[2]),int(sys.argv[3]))
    elif op=='move': move(int(sys.argv[2]),int(sys.argv[3]),'move pointer outside client')
    elif op=='capture': capture(sys.argv[2],int(sys.argv[3]),int(sys.argv[4]))
    elif op=='info': print(json.dumps(app_client(),indent=2))
    else: raise SystemExit('unknown command')
