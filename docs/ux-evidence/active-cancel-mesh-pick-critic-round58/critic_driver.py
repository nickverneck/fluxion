#!/usr/bin/env python3
"""Read-only native Wayland Workbench UX walkthrough driver."""
from __future__ import annotations
import datetime, json, os, subprocess, sys, time
from pathlib import Path
import gi
gi.require_version("Atspi", "2.0")
from gi.repository import Atspi
ROOT=Path(__file__).resolve().parent
CLASS="com.electrocad.workbench"
Atspi.init()
def run(args, **kw): return subprocess.run(args, check=True, text=True, capture_output=True, **kw).stdout.strip()
def hypr(code):
    out=run(["hyprctl","eval",code])
    if out != "ok": raise RuntimeError(out)
def log(event, **data):
    row={"at":datetime.datetime.now().astimezone().isoformat(timespec="milliseconds"),"event":event,**data}
    with (ROOT/"input-log.jsonl").open("a") as f: f.write(json.dumps(row,ensure_ascii=False)+"\n")
    print(json.dumps(row,ensure_ascii=False),flush=True)
def clients(): return json.loads(run(["hyprctl","clients","-j"]))
def client(pid=None):
    return next(c for c in clients() if c.get("class")==CLASS and (pid is None or c.get("pid")==pid))
def app():
    pid=client()["pid"]
    desk=Atspi.get_desktop(0)
    for i in range(desk.get_child_count()):
        n=desk.get_child_at_index(i)
        if n:
            try:
                if n.get_process_id()==pid: return n
            except Exception: pass
    raise RuntimeError("Workbench process missing from AT-SPI desktop")
def walk(n):
    yield n
    for i in range(n.get_child_count()):
        ch=n.get_child_at_index(i)
        if ch: yield from walk(ch)
def node_name(n):
    try: return n.get_name() or ""
    except Exception: return ""
def row(n):
    s=n.get_state_set()
    def has(v):
        try: return s.contains(getattr(Atspi.StateType,v))
        except Exception: return False
    out={"name":node_name(n),"role":n.get_role_name(),"focused":has("FOCUSED"),"selected":has("SELECTED"),"enabled":has("ENABLED"),"showing":has("SHOWING"),"focusable":has("FOCUSABLE")}
    try:
        d=n.get_description()
        if d: out["description"]=d
    except Exception: pass
    try:
        b=Atspi.Component.get_extents(n,Atspi.CoordType.SCREEN)
        out["extents"]=[b.x,b.y,b.width,b.height]
    except Exception: pass
    try:
        if n.get_n_actions(): out["actions"]=[n.get_action_name(i) for i in range(n.get_n_actions())]
    except Exception: pass
    return out
def nodes(): return list(walk(app()))
def named(target):
    matches=[n for n in nodes() if node_name(n)==target]
    if not matches: raise RuntimeError(f"AT-SPI node not found: {target!r}")
    return matches[0]
def snapshot(label):
    c=client(); data=[row(n) for n in nodes() if node_name(n)]
    (ROOT/f"{label}.json").write_text(json.dumps({"label":label,"client":c,"nodes":data},indent=2,ensure_ascii=False)+"\n")
    log("snapshot",label=label,node_count=len(data),client=c)
def capture(label):
    c=client(); path=ROOT/f"{label}.png"
    run(["grim","-g",f"{c['at'][0]},{c['at'][1]} {c['size'][0]}x{c['size'][1]}",str(path)])
    log("screenshot",label=label,path=path.name,client=c)
def click(target):
    n=named(target); count=n.get_n_actions(); ok=count>0 and n.do_action(0)
    log("atspi-click",target=target,actions=count,ok=bool(ok),node=row(n))
    if not ok: raise RuntimeError(f"click failed: {target}")
    time.sleep(.4)
def key(value,mods=""):
    addr="address:"+client()["address"]
    expr="hl.dispatch(hl.dsp.send_shortcut({window="+json.dumps(addr)+",key="+json.dumps(value)+",mods="+json.dumps(mods)+"}))"
    hypr(expr); log("key",key=value,mods=mods); time.sleep(.2)
def resize(w,h):
    addr="address:"+client()["address"]
    hypr("hl.dispatch(hl.dsp.window.resize({window="+json.dumps(addr)+f",x={w},y={h},relative=false}}))")
    hypr("hl.dispatch(hl.dsp.window.move({window="+json.dumps(addr)+",x=100,y=100,relative=false}))")
    time.sleep(.7); c=client()
    if c["size"] != [w,h] or c["at"] != [100,100] or c["xwayland"]: raise RuntimeError(f"unexpected resized client {c}")
    log("resize",client=c)
def pointer_click(local_x,local_y):
    c=client(); x,y=c["at"]; x+=local_x; y+=local_y
    hypr("hl.dispatch(hl.dsp.cursor.move({x="+str(x)+",y="+str(y)+"}))")
    time.sleep(.08)
    addr="address:"+c["address"]
    for state in ("down","up"):
        hypr("hl.dispatch(hl.dsp.send_key_state({window="+json.dumps(addr)+",key=\"mouse:272\",state="+json.dumps(state)+",mods=\"\"}))")
        time.sleep(.08)
    log("synthetic-pointer-click",client=c,local=[local_x,local_y],global_=[x,y])
    time.sleep(.4)
def key(value,mods=""):
    addr="address:"+client()["address"]
    hypr("hl.dispatch(hl.dsp.send_shortcut({window="+json.dumps(addr)+",key="+json.dumps(value)+",mods="+json.dumps(mods)+"}))")
    log("synthetic-key",key=value,mods=mods)
    time.sleep(.12)
def type_text(value):
    for ch in value:
        key({"/":"slash",".":"period","_":"underscore","-":"minus",":":"semicolon"}.get(ch,ch))
if __name__=="__main__":
    op=sys.argv[1]
    if op=="nodes": print(json.dumps([row(n) for n in nodes() if node_name(n)],indent=2,ensure_ascii=False))
    elif op=="snapshot": snapshot(sys.argv[2])
    elif op=="capture": capture(sys.argv[2])
    elif op=="click": click(sys.argv[2])
    elif op=="key": key(sys.argv[2],sys.argv[3] if len(sys.argv)>3 else "")
    elif op=="resize": resize(int(sys.argv[2]),int(sys.argv[3]))
    elif op=="pointer": pointer_click(int(sys.argv[2]),int(sys.argv[3]))
    elif op=="key": key(sys.argv[2],sys.argv[3] if len(sys.argv)>3 else "")
    elif op=="type": type_text(sys.argv[2])
    elif op=="window": print(json.dumps(client(),indent=2))
    else: raise SystemExit("unknown operation")
