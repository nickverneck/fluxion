#!/usr/bin/env python3
"""Capture held draw-once recovery immediately after the successful-draw log."""
import datetime
import json
import os
from pathlib import Path
import signal
import subprocess
import time

OUT = Path(__file__).resolve().parent
BIN = Path("target/workbench-ui/debug/electrocad-workbench-prototype").resolve()
WIDTH, HEIGHT = 1256, 756


def stamp():
    return datetime.datetime.now().astimezone().isoformat(timespec="milliseconds")


def run(cmd, check=True):
    p = subprocess.run(cmd, capture_output=True, text=True)
    if check and p.returncode:
        raise RuntimeError(f"{cmd!r}: {p.returncode}\n{p.stdout}\n{p.stderr}")
    return p.stdout.strip()


def log(msg):
    with (OUT / "input-log.txt").open("a", encoding="utf-8") as f:
        f.write(f"{stamp()} monotonic={time.monotonic():.6f} {msg}\n")


def lua(code, desc):
    log(f"Hyprland eval {desc}: {code}")
    out = run(["hyprctl", "eval", code], check=False)
    log(f"Hyprland eval result: {out}")
    if out != "ok":
        raise RuntimeError(f"Hyprland eval failed: {out}")


def clients():
    return json.loads(run(["hyprctl", "clients", "-j"]))


def capture(name):
    t0 = time.monotonic()
    run(["grim", "-g", f"100,100 {WIDTH}x{HEIGHT}", str(OUT / name)])
    log(f"capture={name} duration_ms={(time.monotonic()-t0)*1000:.1f}")


def main():
    (OUT / "input-log.txt").write_text("", encoding="utf-8")
    (OUT / "clients-before.json").write_text(run(["hyprctl", "clients", "-j"]) + "\n", encoding="utf-8")
    (OUT / "active-workspace-before.json").write_text(run(["hyprctl", "activeworkspace", "-j"]) + "\n", encoding="utf-8")
    (OUT / "monitors-before.json").write_text(run(["hyprctl", "monitors", "-j"]) + "\n", encoding="utf-8")
    (OUT / "environment.txt").write_text(
        f"Captured {stamp()}\nHyprland: {run(['hyprctl','version']).splitlines()[0]}\n"
        f"WAYLAND_DISPLAY={os.environ.get('WAYLAND_DISPLAY')}\n"
        f"Binary: {BIN}\nSHA-256: {run(['sha256sum', str(BIN)])}\n"
        f"Client target: {WIDTH}x{HEIGHT} logical px at origin (100,100), native Wayland\n"
        f"Fault: draw-once held for 10000 ms\n", encoding="utf-8")
    app_log = OUT / "app.log"
    env = os.environ.copy()
    env["ELECTROCAD_VIEWPORT_FAULT"] = "draw-once"
    env["ELECTROCAD_VIEWPORT_FAULT_HOLD_MS"] = "10000"
    started = time.monotonic()
    log(f"launch binary={BIN}; monotonic_start={started:.6f}; fault=draw-once hold=10000ms")
    proc = None
    try:
        with app_log.open("w", encoding="utf-8") as stdout:
            proc = subprocess.Popen([str(BIN)], env=env, stdout=stdout, stderr=subprocess.STDOUT,
                                    stdin=subprocess.DEVNULL, start_new_session=True)
            log(f"launched PID={proc.pid}")
            end = time.monotonic() + 8
            c = None
            while time.monotonic() < end:
                c = next((x for x in clients() if x.get("pid") == proc.pid), None)
                if c:
                    break
                time.sleep(.05)
            if not c:
                raise TimeoutError("No native Wayland client appeared")
            address = "address:" + c["address"]
            lua(f'hl.dispatch(hl.dsp.window.float({{window="{address}",action="set"}}))', "float app")
            time.sleep(.15)
            lua(f'hl.dispatch(hl.dsp.window.resize({{window="{address}",x={WIDTH},y={HEIGHT},relative=false}}))', "resize exact target")
            lua(f'hl.dispatch(hl.dsp.window.move({{window="{address}",x=100,y=100,relative=false}}))', "place at (100,100)")
            time.sleep(.3)
            c = next(x for x in clients() if x["address"] == c["address"])
            if c["size"] != [WIDTH, HEIGHT] or c["at"] != [100, 100] or c["xwayland"]:
                raise RuntimeError(f"Unexpected client geometry/backend: {c}")
            (OUT / "client-during.json").write_text(json.dumps(c, indent=2) + "\n", encoding="utf-8")
            log(f"verified native Wayland client={json.dumps(c, sort_keys=True)}")

            failure_end = time.monotonic() + 7
            while time.monotonic() < failure_end:
                contents = app_log.read_text(encoding="utf-8", errors="replace")
                if "Injected one-shot draw failure" in contents:
                    log(f"observed failure T+{time.monotonic()-started:.3f}s: {contents.strip()}")
                    break
                time.sleep(.02)
            else:
                raise RuntimeError("No draw-once failure diagnostic")
            time.sleep(.4)
            capture("held.png")

            # Click inside the banner, then leave it untouched until the 10-second hold expires.
            lua("hl.dispatch(hl.dsp.cursor.move({x=600,y=265}))", "move pointer to client-local (500,165) within banner")
            time.sleep(.08)
            lua(f'hl.dispatch(hl.dsp.send_key_state({{window="{address}",key="mouse:272",state="down",mods=""}}))', "left button down on banner")
            time.sleep(.08)
            lua(f'hl.dispatch(hl.dsp.send_key_state({{window="{address}",key="mouse:272",state="up",mods=""}}))', "left button up on banner")
            time.sleep(.2)
            capture("held-after-click.png")
            log("waiting for successful-draw recovery log")

            recovered = None
            end = time.monotonic() + 12
            while time.monotonic() < end:
                contents = app_log.read_text(encoding="utf-8", errors="replace")
                if "recovered after a successful draw" in contents:
                    recovered = time.monotonic()
                    log(f"detected successful-draw log T+{recovered-started:.3f}s")
                    break
                time.sleep(.005)
            if recovered is None:
                raise RuntimeError("No successful-draw recovery log")

            # Record actual capture completion times. grim latency means these are observations,
            # not exact compositor presentation timestamps.
            capture("recovered-0ms.png")
            for delay_ms, name in [(100, "recovered-100ms.png"), (250, "recovered-250ms.png"),
                                   (500, "recovered-500ms.png"), (1000, "recovered-1000ms.png")]:
                remaining = recovered + delay_ms / 1000 - time.monotonic()
                if remaining > 0:
                    time.sleep(remaining)
                capture(name)
            remaining = recovered + 2.0 - time.monotonic()
            if remaining > 0:
                time.sleep(remaining)
            capture("recovered-settled-2000ms.png")
            log(f"final app output: {app_log.read_text(encoding='utf-8',errors='replace').strip()}")
    finally:
        if proc is not None and proc.poll() is None:
            proc.send_signal(signal.SIGTERM)
            try:
                proc.wait(timeout=4)
            except subprocess.TimeoutExpired:
                proc.kill()
                proc.wait(timeout=2)
            log(f"test process exit code={proc.returncode}")
        # Restore the inherited desktop baseline from round49 (Ghostty only, workspace 1,
        # cursor at logical position 158,0) and record final state.
        run(["hyprctl", "dispatch", "movecursor", "158", "0"], check=False)
        (OUT / "clients-after.json").write_text(run(["hyprctl", "clients", "-j"]) + "\n", encoding="utf-8")
        (OUT / "active-workspace-after.json").write_text(run(["hyprctl", "activeworkspace", "-j"]) + "\n", encoding="utf-8")
        log("test app closed; cursor restored to (158,0); final desktop snapshots recorded")


if __name__ == "__main__":
    main()
