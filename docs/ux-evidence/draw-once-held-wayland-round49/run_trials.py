#!/usr/bin/env python3
import datetime
import json
import os
from pathlib import Path
import signal
import subprocess
import time

OUT = Path(__file__).resolve().parent
BIN = Path('target/workbench-ui/debug/electrocad-workbench-prototype').resolve()

def stamp():
    return datetime.datetime.now().astimezone().isoformat(timespec='milliseconds')

def record(path, message):
    with path.open('a', encoding='utf-8') as f:
        f.write(f'{stamp()} {message}\n')

def run(cmd, *, check=True):
    result = subprocess.run(cmd, text=True, capture_output=True)
    if check and result.returncode:
        raise RuntimeError(f'{cmd!r}: exit {result.returncode}\n{result.stdout}\n{result.stderr}')
    return result.stdout.strip()

def lua(code, log, desc):
    record(log, f'Hyprland eval: {desc}: {code}')
    out = run(['hyprctl', 'eval', code], check=False)
    record(log, f'Hyprland eval result: {out}')
    if out != 'ok':
        raise RuntimeError(f'Hyprland eval failed for {desc}: {out}')

def clients():
    return json.loads(run(['hyprctl', 'clients', '-j']))

def wait_client(pid, timeout=8):
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        for c in clients():
            if c.get('pid') == pid:
                return c
        time.sleep(.05)
    raise TimeoutError(f'No Hyprland client for pid {pid}')

def resize_and_place(c, width, height, log):
    address = 'address:' + c['address']
    lua(f'hl.dispatch(hl.dsp.window.float({{window="{address}",action="set"}}))', log, 'set test client floating')
    time.sleep(.15)
    lua(f'hl.dispatch(hl.dsp.window.resize({{window="{address}",x={width},y={height},relative=false}}))', log, f'resize to {width}x{height}')
    lua(f'hl.dispatch(hl.dsp.window.move({{window="{address}",x=100,y=100,relative=false}}))', log, 'place at logical (100,100)')
    time.sleep(.25)
    c = next(x for x in clients() if x['address'] == c['address'])
    if c['size'] != [width, height] or c['at'] != [100, 100] or c['xwayland']:
        raise RuntimeError(f'Unexpected client geometry/backend: {c}')
    return c

def capture(name, width, height, log):
    path = OUT / name
    run(['grim', '-g', f'100,100 {width}x{height}', str(path)])
    record(log, f'Captured {name} from logical origin (100,100), size {width}x{height}')

def trial(label, width, height):
    log = OUT / f'{label}-input-log.txt'
    app_log = OUT / f'{label}-app.log'
    record(log, f'Trial start {label}, target client size {width}x{height}; binary={BIN}')
    record(log, f'Binary SHA-256: {run(["sha256sum", str(BIN)])}')
    env = os.environ.copy()
    env['ELECTROCAD_VIEWPORT_FAULT'] = 'draw-once'
    env['ELECTROCAD_VIEWPORT_FAULT_HOLD_MS'] = '10000'
    started = time.monotonic()
    with app_log.open('w', encoding='utf-8') as stdout:
        proc = subprocess.Popen([str(BIN)], env=env, stdout=stdout, stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL, start_new_session=True)
        record(log, f'Launched PID {proc.pid}; fault=draw-once; hold=10000 ms; environment timestamp monotonic={started:.6f}')
        c = wait_client(proc.pid)
        record(log, f'Initial native client: {json.dumps(c, sort_keys=True)}')
        c = resize_and_place(c, width, height, log)
        record(log, f'Verified native Wayland client geometry: {json.dumps(c, sort_keys=True)}')
        injected_at = None
        deadline = time.monotonic() + 6
        while time.monotonic() < deadline:
            contents = app_log.read_text(encoding='utf-8', errors='replace')
            if 'Injected one-shot draw failure' in contents:
                injected_at = time.monotonic()
                break
            time.sleep(.05)
        if injected_at is None:
            raise RuntimeError(f'No draw-once failure logged; app output: {app_log.read_text(encoding="utf-8",errors="replace")}')
        record(log, f'Observed injected draw error at T+{injected_at-started:.3f}s: {contents.strip()}')
        # Capture while the ten-second held failure is visible. Input is at local (500,165), within the error banner.
        time.sleep(.35)
        capture(f'{label}-held-before-click.png', width, height, log)
        address = 'address:' + c['address']
        lua('hl.dispatch(hl.dsp.cursor.move({x=600,y=265}))', log, 'move pointer to banner, logical screen (600,265), client-local (500,165)')
        time.sleep(.08)
        lua(f'hl.dispatch(hl.dsp.send_key_state({{window="{address}",key="mouse:272",state="down",mods=""}}))', log, 'left button down inside held banner')
        time.sleep(.08)
        lua(f'hl.dispatch(hl.dsp.send_key_state({{window="{address}",key="mouse:272",state="up",mods=""}}))', log, 'left button up inside held banner')
        time.sleep(.18)
        after_click_at = time.monotonic()
        contents_after = app_log.read_text(encoding='utf-8', errors='replace')
        record(log, f'Click completed at T+{after_click_at-started:.3f}s; recovery logged before capture={"recovered after a successful draw" in contents_after}')
        capture(f'{label}-held-after-click.png', width, height, log)
        # Wait for application recovery. If capture is between UI frames, take a settled capture as well.
        recovered_at = None
        end = time.monotonic() + 12
        while time.monotonic() < end:
            contents = app_log.read_text(encoding='utf-8', errors='replace')
            if 'recovered after a successful draw' in contents:
                recovered_at = time.monotonic()
                break
            time.sleep(.05)
        if recovered_at is None:
            raise RuntimeError(f'Recovery not logged: {contents}')
        record(log, f'Observed successful-draw recovery at T+{recovered_at-started:.3f}s')
        capture(f'{label}-recovered-immediate.png', width, height, log)
        time.sleep(1.5)
        capture(f'{label}-recovered-settled.png', width, height, log)
        record(log, f'Final app log: {app_log.read_text(encoding="utf-8", errors="replace").strip()}')
        proc.send_signal(signal.SIGTERM)
        try:
            proc.wait(timeout=4)
        except subprocess.TimeoutExpired:
            proc.kill()
            proc.wait(timeout=2)
        record(log, f'Test process exit code {proc.returncode}; client geometry before close {json.dumps(c, sort_keys=True)}')
    record(log, 'Kept active workspace 1; test client closed; no project save/simulation action performed')

if __name__ == '__main__':
    trial('1000x700', 1000, 700)
    trial('1256x756', 1256, 756)
