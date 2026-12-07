#!/usr/bin/env python3
"""Run matched GPUI callback-family captures on the current Hyprland Wayland session."""
from __future__ import annotations

import argparse
import json
import os
import re
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
EVIDENCE = Path(__file__).resolve().parent
BINARY = Path("/home/nick/dev/fluxion/target/debug/electrocad-workbench-prototype")
SOURCE_COMMIT = "058a8efdda127c1383c7f0ba0989b12f942715a2"
GPUI_PATCH_SHA256 = "feb774b5895bd0b223d78b96c0f4c7acdfbeb93a409ecabb1daba101b80059fc"
BINARY_SHA256 = "f73636fb4740273ec1ef5f8d028c69097db48a9c3151ed64eb4642d81f1813fd"
APP_CLASS = "com.electrocad.workbench"
RESUME_MODE = False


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


def clients() -> list[dict]:
    return json.loads(command(["hyprctl", "clients", "-j"]))


def get_app(pid: int) -> dict | None:
    return next((c for c in clients() if c.get("class") == APP_CLASS and c.get("pid") == pid), None)


def set_size_rule(width: int, height: int) -> None:
    code = f'''if ElectroCADCallbackFamilyCaptureRule then
  ElectroCADCallbackFamilyCaptureRule:set_enabled(false)
end
ElectroCADCallbackFamilyCaptureRule = hl.window_rule({{
  name = "electrocad-callback-capture-{width}",
  match = {{ class = "{APP_CLASS}" }},
  float = true,
  size = {{ {width}, {height} }},
  center = true
}})'''
    hypr_eval(code)


def focus_workspace(name: str) -> None:
    hypr_eval(f'hl.dispatch(hl.dsp.focus({{ workspace = "{name}" }}))')


def run_case(width: int, height: int, condition: str, index: int) -> None:
    label = f"{condition}-{width}-{index:02d}"
    log_path = EVIDENCE / f"run-{label}.log"
    client_path = EVIDENCE / f"run-{label}-client.json"
    meta_path = EVIDENCE / f"run-{label}.meta.json"
    existing = [log_path.exists(), client_path.exists(), meta_path.exists()]
    if any(existing):
        if not RESUME_MODE:
            raise RuntimeError(f"evidence already exists for {label}; use --resume to validate/skip it")
        if not all(existing):
            raise RuntimeError(f"incomplete evidence exists for {label}; preserving it rather than overwriting")
        content = log_path.read_text(errors="replace")
        report_lines = [line for line in content.splitlines() if line.startswith("[gpui-frame-pacing]")]
        if len(report_lines) != 1:
            raise RuntimeError(f"existing {label} log has no unique GPUI summary; preserving it")
        report = report_lines[0]
        expected_size = f"window_logical_px={width}x{height}"
        client = json.loads(client_path.read_text())
        meta = json.loads(meta_path.read_text())
        if expected_size not in report or client.get("size") != [width, height] or client.get("xwayland") is not False:
            raise RuntimeError(f"existing {label} evidence does not match the requested native size; preserving it")
        if (
            meta.get("client_file") != client_path.name
            or meta.get("log_file") != log_path.name
            or meta.get("condition") != condition
            or meta.get("window_logical_px") != [width, height]
            or meta.get("native_wayland") is not True
        ):
            raise RuntimeError(f"existing {label} metadata does not match; preserving it")
        sample_match = re.search(r"gpui_root_prepaint_samples=(\d+)", report)
        sample_count = int(sample_match.group(1)) if sample_match else None
        if condition == "instrumented":
            if sample_count not in (59, 60) or "gpui_root_prepaint_samples_unavailable=0" not in report:
                raise RuntimeError(f"existing {label} instrumented data is incomplete; preserving it")
        elif condition == "control" and sample_count != 0:
            raise RuntimeError(f"existing {label} control unexpectedly has callback samples; preserving it")
        print(f"skipped-existing {label} root_samples={sample_count}", flush=True)
        return
    env = os.environ.copy()
    env.pop("DISPLAY", None)
    env["XDG_SESSION_TYPE"] = "wayland"
    env["ELECTROCAD_FRAME_PACING_DIAGNOSTICS"] = "1"
    env["ELECTROCAD_FRAME_PACING_WINDOW_SIZE"] = f"{width}x{height}"
    env["WAYLAND_DISPLAY"] = os.environ.get("WAYLAND_DISPLAY", "wayland-1")
    if condition == "instrumented":
        env["ELECTROCAD_GPUI_PREPAINT_DIAGNOSTICS"] = "1"
    else:
        env.pop("ELECTROCAD_GPUI_PREPAINT_DIAGNOSTICS", None)

    focus_workspace("3")
    started = time.time()
    with log_path.open("wb") as log:
        proc = subprocess.Popen(
            [str(BINARY)],
            cwd=ROOT,
            env=env,
            stdout=log,
            stderr=subprocess.STDOUT,
            start_new_session=True,
        )
        try:
            mapped = None
            deadline = time.monotonic() + 15
            while time.monotonic() < deadline:
                if proc.poll() is not None:
                    raise RuntimeError(f"app exited early with {proc.returncode}; see {log_path}")
                mapped = get_app(proc.pid)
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

            deadline = time.monotonic() + 18
            while time.monotonic() < deadline:
                if proc.poll() is not None:
                    break
                content = log_path.read_text(errors="replace")
                if "[gpui-frame-pacing]" in content:
                    break
                time.sleep(0.1)
            content = log_path.read_text(errors="replace")
            report_lines = [line for line in content.splitlines() if line.startswith("[gpui-frame-pacing]")]
            if len(report_lines) != 1:
                raise RuntimeError(f"expected one GPUI summary line, got {len(report_lines)}; see {log_path}")
            report = report_lines[0]
            expected_size = f"window_logical_px={width}x{height}"
            if expected_size not in report:
                raise RuntimeError(f"wrong reported logical size; expected {expected_size}; see {log_path}")
            sample_match = re.search(r"gpui_root_prepaint_samples=(\d+)", report)
            sample_count = int(sample_match.group(1)) if sample_match else None
            if condition == "instrumented" and sample_count not in (59, 60):
                raise RuntimeError(f"instrumented run retained {sample_count!r} samples; expected 59 or 60; see {log_path}")
            if condition == "instrumented" and "gpui_root_prepaint_samples_unavailable=0" not in report:
                raise RuntimeError(f"instrumented run reported unavailable samples; see {log_path}")
            if condition == "control" and sample_count != 0:
                raise RuntimeError(f"control unexpectedly reports {sample_count!r} callback samples; see {log_path}")

            # Explicit compositor close keeps each sample a fresh process and clears the canvas.
            hypr_eval(f'hl.dispatch(hl.dsp.window.close({{ window = "address:{mapped["address"]}" }}))')
            try:
                proc.wait(timeout=10)
            except subprocess.TimeoutExpired:
                proc.terminate()
                proc.wait(timeout=5)
                raise RuntimeError(f"window close did not stop process cleanly; see {log_path}")
            if get_app(proc.pid) is not None:
                raise RuntimeError(f"client remained mapped after close; see {log_path}")
        except Exception:
            app = get_app(proc.pid)
            if app is not None:
                try:
                    hypr_eval(f'hl.dispatch(hl.dsp.window.close({{ window = "address:{app["address"]}" }}))')
                except Exception:
                    pass
            try:
                proc.wait(timeout=5)
            except subprocess.TimeoutExpired:
                proc.terminate()
            raise
    (EVIDENCE / f"run-{label}.meta.json").write_text(
        json.dumps(
            {
                "condition": condition,
                "window_logical_px": [width, height],
                "process_pid": proc.pid,
                "native_wayland": True,
                "client_file": client_path.name,
                "log_file": log_path.name,
                "root_prepaint_samples": sample_count,
                "run_status": "complete" if condition != "instrumented" or sample_count == 60 else "valid_partial_sample_count_59",
                "electrocad_base_commit": SOURCE_COMMIT,
                "gpui_patch_sha256": GPUI_PATCH_SHA256,
                "binary_sha256": BINARY_SHA256,
                "session_type": env.get("XDG_SESSION_TYPE"),
                "wayland_display": env.get("WAYLAND_DISPLAY"),
                "wall_elapsed_seconds_including_startup_and_close": round(time.time() - started, 3),
            },
            indent=2,
        )
        + "\n"
    )
    print(f"captured {label}", flush=True)


def restore_workspace() -> None:
    # Always remove the transient size rule and return to the original workspace.
    hypr_eval('''if ElectroCADCallbackFamilyCaptureRule then
  ElectroCADCallbackFamilyCaptureRule:set_enabled(false)
end
ElectroCADCallbackFamilyCaptureRule = nil
hl.dispatch(hl.dsp.focus({ workspace = "1" }))''')


def main() -> int:
    global RESUME_MODE
    parser = argparse.ArgumentParser()
    parser.add_argument("--resume", action="store_true", help="validate and skip complete existing runs; never overwrite evidence")
    RESUME_MODE = parser.parse_args().resume
    if not BINARY.is_file():
        raise RuntimeError(f"missing diagnostic binary: {BINARY}")
    if not os.environ.get("WAYLAND_DISPLAY"):
        raise RuntimeError("WAYLAND_DISPLAY is missing; refusing to start")
    if "DISPLAY" not in os.environ:
        raise RuntimeError("caller DISPLAY was absent; confirm this is the intended Wayland session")
    if not clients() or not any(c.get("class") == "com.mitchellh.ghostty" for c in clients()):
        raise RuntimeError("baseline Ghostty client is not present")

    try:
        # Each size begins with a separate untimed-for-analysis warmup process.
        # The 3 s diagnostic still starts with each measured process's first frame;
        # this is retained and disclosed rather than pretending startup was excluded.
        set_size_rule(1000, 700)
        run_case(1000, 700, "warmup", 0)
        for condition, index in [
            ("instrumented", 1),
            ("control", 1),
            ("control", 2),
            ("instrumented", 2),
            ("instrumented", 3),
            ("control", 3),
            ("instrumented", 4),
            ("control", 4),
        ]:
            run_case(1000, 700, condition, index)

        set_size_rule(1256, 756)
        run_case(1256, 756, "warmup", 0)
        for condition, index in [
            ("control", 1),
            ("instrumented", 1),
            ("instrumented", 2),
            ("control", 2),
            ("control", 3),
            ("instrumented", 3),
            ("instrumented", 4),
            ("control", 4),
        ]:
            run_case(1256, 756, condition, index)
    finally:
        restore_workspace()
    print("capture set validated; transient rule disabled and workspace 1 restored", flush=True)
    return 0


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except Exception as error:
        print(f"capture failed: {error}", file=sys.stderr)
        raise
