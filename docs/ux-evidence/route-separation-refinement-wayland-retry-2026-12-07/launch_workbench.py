"""Launch the reviewed Workbench binary as a detached native Wayland client."""
import json
import os
import subprocess
import sys
import time
from pathlib import Path

OUT = Path(__file__).resolve().parent
ROOT = OUT.parents[2]
BINARY = ROOT / "target/workbench-ui/debug/electrocad-workbench-prototype"
APP_CLASS = "com.electrocad.workbench"


def run(args):
    return subprocess.check_output(args, text=True).strip()


def clients():
    return json.loads(run(["hyprctl", "-j", "clients"]))


width, height = (int(value) for value in sys.argv[1:3])
if width not in (1000, 1256) or height not in (700, 756):
    raise SystemExit("use 1000 700 or 1256 756")
if any(client.get("class") == APP_CLASS for client in clients()):
    raise SystemExit("a Workbench client is already mapped; refusing to launch another")

rule = f'''if ElectroCADRouteRetryRule then
  ElectroCADRouteRetryRule:set_enabled(false)
end
ElectroCADRouteRetryRule = hl.window_rule({{
  name = "electrocad-route-refinement-retry-{width}",
  match = {{ class = "{APP_CLASS}" }},
  float = true,
  size = {{ {width}, {height} }},
  center = true
}})
hl.dispatch(hl.dsp.focus({{ workspace = "3" }}))'''
run(["hyprctl", "eval", rule])

env = os.environ.copy()
env.pop("DISPLAY", None)
env["XDG_SESSION_TYPE"] = "wayland"
env["WAYLAND_DISPLAY"] = "wayland-1"
log_path = OUT / f"workbench-{width}x{height}.log"
with log_path.open("wb") as log:
    proc = subprocess.Popen(
        [str(BINARY)],
        cwd=ROOT,
        env=env,
        stdout=log,
        stderr=subprocess.STDOUT,
        start_new_session=True,
    )

deadline = time.monotonic() + 15
mapped = None
while time.monotonic() < deadline:
    code = proc.poll()
    if code is not None:
        raise SystemExit(f"Workbench exited before map: {code}; see {log_path}")
    mapped = next(
        (item for item in clients() if item.get("class") == APP_CLASS and item.get("pid") == proc.pid),
        None,
    )
    if mapped:
        break
    time.sleep(0.1)
if not mapped:
    raise SystemExit(f"Workbench did not map; pid={proc.pid}; see {log_path}")
if mapped.get("xwayland") is not False or mapped.get("size") != [width, height]:
    raise SystemExit(f"unexpected mapped client: {mapped}")

meta = {
    "pid": proc.pid,
    "client": mapped,
    "binary": str(BINARY),
    "log": str(log_path),
    "logical_size": [width, height],
    "native_wayland": True,
    "detached_session": True,
    "environment": {
        "WAYLAND_DISPLAY": env.get("WAYLAND_DISPLAY"),
        "XDG_SESSION_TYPE": env.get("XDG_SESSION_TYPE"),
        "DISPLAY": env.get("DISPLAY"),
    },
}
(OUT / f"workbench-{width}x{height}.json").write_text(
    json.dumps(meta, indent=2) + "\n", encoding="utf-8"
)
print(json.dumps(meta, indent=2))
