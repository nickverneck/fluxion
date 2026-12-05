#!/usr/bin/env python3
import json, subprocess, time
OUT='/tmp/electrocad-native-window-lifecycle-ascii-2026-12-05'
def lua(code):
    p=subprocess.run(['hyprctl','eval',code],text=True,capture_output=True,check=True)
    if p.stdout.strip()!='ok': raise RuntimeError((p.stdout,p.stderr))
    return p.stdout.strip()
def move(x,y):
    lua(f'hl.dispatch(hl.dsp.cursor.move({{x={x},y={y}}}))'); time.sleep(.15)
def click(x,y):
    move(x,y); lua('hl.dispatch(hl.dsp.send_shortcut({key="mouse:272",mods=""}))'); time.sleep(.35)
def key(key,mods=''):
    lua('hl.dispatch(hl.dsp.send_shortcut({key='+json.dumps(key)+',mods='+json.dumps(mods)+'}))'); time.sleep(.08)
def type_text(s):
    for ch in s:
        if ch==' ': key('space')
        elif ch.isupper(): key(ch.lower(),'SHIFT')
        else: key(ch)
def clients(label):
    raw=subprocess.check_output(['hyprctl','clients','-j'],text=True)
    cs=json.loads(raw); c=next(x for x in cs if x['class']=='com.electrocad.workbench')
    open(f'{OUT}/wayland-{label}-client.json','w').write(json.dumps(c,indent=2)+'\n')
    return c
if __name__=='__main__':
    c=clients('current'); print('client',c['address'],c['at'],c['size'],c['xwayland'],c['title'])
    if len(__import__('sys').argv)>1 and __import__('sys').argv[1]=='rename':
        click(145,158); key('a','CTRL'); type_text('Wayland Lifecycle'); time.sleep(.8)
        print(json.dumps(clients('renamed'),indent=2)); subprocess.run(['grim',f'{OUT}/wayland-renamed.png'],check=True)
    elif len(__import__('sys').argv)>1 and __import__('sys').argv[1]=='open':
        path='/tmp/electrocad-title-open-test.json'
        click(145,226); key('a','CTRL')
        subprocess.run(['wl-copy'],input=path.encode(),check=True)
        key('v','CTRL'); time.sleep(.4); key('Return'); time.sleep(.6)
        c=clients('confirmation'); print(json.dumps(c,indent=2)); subprocess.run(['grim',f'{OUT}/wayland-open-confirmation.png'],check=True)
