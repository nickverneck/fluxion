#!/usr/bin/env python3
"""Capture opt-in viewport GPU timestamp diagnostics on native Hyprland Wayland."""
from __future__ import annotations

import hashlib
import json
import os
import re
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
EVIDENCE = Path(os.environ.get("ELECTROCAD_GPU_TIMESTAMP_EVIDENCE", Path(__file__).resolve().parent))
BINARY = Path("/dev/shm/electrocad-gpu-timestamp-debug")
APP_CLASS = "com.electrocad.workbench"
RULE_NAME = "ElectroCADGpuTimestampCaptureRule"
SIZES = [(1000, 700), (1256, 756)]
REPETITIONS = 4


def command(args: list[str], *, check: bool = True, timeout: float = 8) -> str:
    result = subprocess.run(args, check=False, capture_output=True, text=True, timeout=timeout)
    if check and result.returncode:
        raise RuntimeError(f"command failed ({result.returncode}): {args}\n{result.stdout}\n{result.stderr}")
    return result.stdout.strip()


def hypr_eval(code: str) -> str:
    output = command(["hyprctl", "eval", code])
    if output.startswith("error:"):
        raise RuntimeError(output)
    return output


def hypr_json(name: str) -> object:
    return json.loads(command(["hyprctl", name, "-j"]))


def clients() -> list[dict]:
    return hypr_json("clients")


def app_for_pid(pid: int) -> dict | None:
    return next((c for c in clients() if c.get("class") == APP_CLASS and c.get("pid") == pid), None)


def config_hash() -> str:
    base = Path.home() / ".config" / "hypr"
    digest = hashlib.sha256()
    for path in sorted(p for p in base.rglob("*") if p.is_file()):
        digest.update(str(path.relative_to(base)).encode())
        digest.update(path.read_bytes())
    return digest.hexdigest()


def snapshot(label: str) -> None:
    for name in ["activewindow", "activeworkspace", "clients", "monitors", "workspaces"]:
        (EVIDENCE / f"{label}-{name}.json").write_text(
            json.dumps(hypr_json(name), indent=2) + "\n"
        )
    (EVIDENCE / f"{label}-cursor.txt").write_text(command(["hyprctl", "cursorpos"]) + "\n")
    (EVIDENCE / f"{label}-hyprland-config.sha256").write_text(config_hash() + "\n")


def set_size_rule(width: int, height: int) -> None:
    hypr_eval(f'''if {RULE_NAME} then
  {RULE_NAME}:set_enabled(false)
end
{RULE_NAME} = hl.window_rule({{
  name = "electrocad-gpu-timestamp-{width}x{height}",
  match = {{ class = "{APP_CLASS}" }},
  float = true,
  size = {{ {width}, {height} }},
  center = true
}})''')


def capture_screenshot(client: dict, path: Path) -> None:
    x, y = client["at"]
    width, height = client["size"]
    subprocess.run(
        ["grim", "-g", f"{x},{y} {width}x{height}", str(path)],
        check=True,
        timeout=8,
    )


def run_case(width: int, height: int, condition: str, index: int, warmup: bool = False) -> None:
    label = f"{condition}-{width}-{index:02d}"
    prefix = "warmup" if warmup else "run"
    log_path = EVIDENCE / f"{prefix}-{label}.log"
    client_path = EVIDENCE / f"{prefix}-{label}-client.json"
    meta_path = EVIDENCE / f"{prefix}-{label}.meta.json"
    env = os.environ.copy()
    env.pop("DISPLAY", None)
    env["XDG_SESSION_TYPE"] = "wayland"
    env["ELECTROCAD_FRAME_PACING_DIAGNOSTICS"] = "1"
    env["ELECTROCAD_FRAME_PACING_WINDOW_SIZE"] = f"{width}x{height}"
    env["WAYLAND_DISPLAY"] = os.environ["WAYLAND_DISPLAY"]
    if condition == "instrumented":
        env["ELECTROCAD_GPU_TIMESTAMP_QUERIES"] = "1"
    else:
        env.pop("ELECTROCAD_GPU_TIMESTAMP_QUERIES", None)

    started = time.monotonic()
    with log_path.open("wb") as log:
        proc = subprocess.Popen(
            [str(BINARY)], cwd=ROOT, env=env, stdout=log, stderr=subprocess.STDOUT,
            start_new_session=True,
        )
        try:
            mapped = None
            deadline = time.monotonic() + 20
            while time.monotonic() < deadline:
                if proc.poll() is not None:
                    raise RuntimeError(f"app exited early with {proc.returncode}; see {log_path}")
                mapped = app_for_pid(proc.pid)
                if mapped:
                    break
                time.sleep(0.1)
            if mapped is None:
                raise RuntimeError(f"app did not map; see {log_path}")
            if mapped.get("xwayland") is not False:
                raise RuntimeError(f"candidate is not native Wayland: {mapped}")
            if mapped.get("size") != [width, height] or not mapped.get("floating"):
                raise RuntimeError(f"window rule did not set exact floating size: {mapped}")
            client_path.write_text(json.dumps(mapped, indent=2) + "\n")
            deadline = time.monotonic() + 20
            while time.monotonic() < deadline:
                if proc.poll() is not None:
                    break
                content = log_path.read_text(errors="replace")
                if "[gpui-frame-pacing]" in content:
                    break
                time.sleep(0.1)
            content = log_path.read_text(errors="replace")
            frame_lines = [line for line in content.splitlines() if line.startswith("[gpui-frame-pacing]")]
            if len(frame_lines) != 1 or f"window_logical_px={width}x{height}" not in frame_lines[0]:
                raise RuntimeError(f"expected one correctly sized frame summary; see {log_path}")
            if "[viewport] Viewport initialization failed" in content or "[viewport] draw failed" in content:
                raise RuntimeError(f"viewport failure was logged; see {log_path}")
            timestamp_summary = [line for line in content.splitlines() if line.startswith("[gpu-timestamp-summary]")]
            unavailable = [line for line in content.splitlines() if line.startswith("[gpu-timestamp]") and "status=unavailable" in line]
            sample_lines = [line for line in content.splitlines() if line.startswith("[gpu-timestamp-sample]")]
            valid_sample_lines = [line for line in sample_lines if "status=valid" in line]
            if condition == "instrumented" and not (timestamp_summary or unavailable):
                raise RuntimeError(f"instrumented run had neither measurements nor explicit unavailable status; see {log_path}")
            if condition == "control" and (timestamp_summary or sample_lines):
                raise RuntimeError(f"control unexpectedly produced GPU timestamp samples; see {log_path}")
            if timestamp_summary:
                status = "complete" if "status=complete" in timestamp_summary[0] else "partial"
                if status == "complete" and len(valid_sample_lines) != 60:
                    raise RuntimeError(f"complete timestamp capture has {len(valid_sample_lines)} valid samples; see {log_path}")
            else:
                status = "unavailable" if unavailable else "not-instrumented"

            if not warmup and index == 1:
                capture_screenshot(mapped, EVIDENCE / f"screen-{condition}-{width}.png")

            hypr_eval(f'hl.dispatch(hl.dsp.window.close({{ window = "address:{mapped["address"]}" }}))')
            try:
                proc.wait(timeout=10)
            except subprocess.TimeoutExpired:
                proc.terminate()
                proc.wait(timeout=5)
                raise RuntimeError(f"window close did not stop process cleanly; see {log_path}")
            if app_for_pid(proc.pid) is not None:
                raise RuntimeError(f"client remained mapped after close; see {log_path}")
        except Exception:
            mapped = app_for_pid(proc.pid)
            if mapped is not None:
                try:
                    hypr_eval(f'hl.dispatch(hl.dsp.window.close({{ window = "address:{mapped["address"]}" }}))')
                except Exception:
                    pass
            try:
                proc.wait(timeout=5)
            except subprocess.TimeoutExpired:
                proc.terminate()
            raise
    meta_path.write_text(json.dumps({
        "condition": condition,
        "window_logical_px": [width, height],
        "native_wayland": True,
        "xwayland": False,
        "binary_sha256": hashlib.sha256(BINARY.read_bytes()).hexdigest(),
        "client_file": client_path.name,
        "log_file": log_path.name,
        "frame_summary": frame_lines[0],
        "timestamp_summary": timestamp_summary[0] if timestamp_summary else None,
        "timestamp_unavailable": unavailable[0] if unavailable else None,
        "raw_valid_samples": len(valid_sample_lines),
        "timestamp_status": status,
        "exit_code_after_compositor_close": proc.returncode,
        "elapsed_seconds_including_startup_capture_and_close": round(time.monotonic() - started, 3),
        "warmup": warmup,
    }, indent=2) + "\n")
    print(f"captured {prefix}-{label} timestamp_status={status}", flush=True)


def restore(original_workspace: dict, original_window: dict) -> None:
    hypr_eval(f'''if {RULE_NAME} then
  {RULE_NAME}:set_enabled(false)
end
{RULE_NAME} = nil''')
    command(["hyprctl", "dispatch", "workspace", str(original_workspace["id"])], check=False)
    address = original_window.get("address") if original_window else None
    if address:
        command(["hyprctl", "dispatch", "focuswindow", f"address:{address}"], check=False)


def main() -> int:
    if not BINARY.is_file():
        raise RuntimeError(f"missing diagnostic binary: {BINARY}")
    if not os.environ.get("WAYLAND_DISPLAY"):
        raise RuntimeError("WAYLAND_DISPLAY is missing; refusing to start")
    if os.environ.get("XDG_SESSION_TYPE") not in (None, "", "wayland"):
        raise RuntimeError("caller session is not Wayland; refusing to start")
    if not any(c.get("class") == "com.mitchellh.ghostty" for c in clients()):
        raise RuntimeError("baseline Ghostty client is not present")

    original_workspace = hypr_json("activeworkspace")
    original_window = hypr_json("activewindow")
    snapshot("before")
    try:
        for width, height in SIZES:
            set_size_rule(width, height)
            run_case(width, height, "control", 0, warmup=True)
            run_case(width, height, "instrumented", 0, warmup=True)
            order = [
                ("control", 1), ("instrumented", 1),
                ("instrumented", 2), ("control", 2),
                ("control", 3), ("instrumented", 3),
                ("instrumented", 4), ("control", 4),
            ]
            for condition, index in order:
                run_case(width, height, condition, index)
    finally:
        restore(original_workspace, original_window)
        snapshot("after")
    print("capture set complete; temporary rule removed and initial workspace/window restored", flush=True)
    return 0


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except Exception as error:
        print(f"capture failed: {error}", file=sys.stderr)
        raise
