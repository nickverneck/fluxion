#!/usr/bin/env python3
"""Capture repeated opt-in metrics-construction timings on native Hyprland Wayland."""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import subprocess
import time
from datetime import datetime, timezone
from pathlib import Path


ROOT = Path(__file__).resolve().parents[4]
OUT = Path(__file__).resolve().parent
BINARY = ROOT / "prototypes/workbench-ui/target/debug/electrocad-workbench-prototype"
APP_CLASS = "com.electrocad.workbench"
SIZES = ((1000, 700), (1256, 756))
MEASURED_REPEATS = 3


def run(args: list[str], *, check: bool = True, timeout: float = 8) -> str:
    result = subprocess.run(args, check=False, capture_output=True, text=True, timeout=timeout)
    if check and result.returncode:
        raise RuntimeError(
            f"command failed ({result.returncode}): {args}\n{result.stdout}\n{result.stderr}"
        )
    return result.stdout.strip()


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as source:
        for block in iter(lambda: source.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def hypr_eval(expression: str) -> None:
    output = run(["hyprctl", "eval", expression])
    if output.startswith("error:"):
        raise RuntimeError(output)


def clients() -> list[dict]:
    return json.loads(run(["hyprctl", "clients", "-j"]))


def app_client(pid: int | None = None) -> dict | None:
    return next(
        (
            client
            for client in clients()
            if client.get("class") == APP_CLASS
            and (pid is None or client.get("pid") == pid)
        ),
        None,
    )


def set_size_rule(width: int, height: int) -> None:
    hypr_eval(
        f'''if ElectroCADMetricConstructionRule then
  ElectroCADMetricConstructionRule:set_enabled(false)
end
ElectroCADMetricConstructionRule = hl.window_rule({{
  name = "electrocad-metric-construction-{width}",
  match = {{ class = "{APP_CLASS}" }},
  float = true,
  size = {{ {width}, {height} }},
  center = true
}})'''
    )
    hypr_eval('hl.dispatch(hl.dsp.focus({workspace="3"}))')


def metric_line(log_path: Path, *, deadline: float) -> tuple[str, str]:
    while time.monotonic() < deadline:
        try:
            lines = log_path.read_text(errors="replace").splitlines()
        except FileNotFoundError:
            lines = []
        frame_lines = [line for line in lines if line.startswith("[gpui-frame-pacing]")]
        metric_lines = [
            line for line in lines if line.startswith("[simulation-metrics-construction]")
        ]
        if frame_lines and metric_lines:
            if len(frame_lines) != 1 or len(metric_lines) != 1:
                raise RuntimeError(f"non-unique diagnostic lines in {log_path}")
            return frame_lines[0], metric_lines[0]
        time.sleep(0.05)
    tail = "\n".join(log_path.read_text(errors="replace").splitlines()[-20:])
    raise RuntimeError(f"timing report did not appear in {log_path}:\n{tail}")


def capture_run(
    variant: str,
    output_dir: Path,
    binary: Path,
    width: int,
    height: int,
    label: str,
    source_sha: str,
    binary_sha: str,
) -> dict:
    stem = f"{variant}-{width}x{height}-{label}"
    log_path = output_dir / f"{stem}.log"
    meta_path = output_dir / f"{stem}.json"
    if log_path.exists() or meta_path.exists():
        raise RuntimeError(f"preserving existing evidence rather than overwriting {stem}")

    set_size_rule(width, height)
    env = os.environ.copy()
    env.pop("DISPLAY", None)
    env["XDG_SESSION_TYPE"] = "wayland"
    env["WAYLAND_DISPLAY"] = os.environ.get("WAYLAND_DISPLAY", "wayland-1")
    env["ELECTROCAD_FRAME_PACING_DIAGNOSTICS"] = "1"
    env["ELECTROCAD_FRAME_PACING_WINDOW_SIZE"] = f"{width}x{height}"
    env["ELECTROCAD_METRIC_CONSTRUCTION_DIAGNOSTICS"] = "1"

    started = datetime.now(timezone.utc).isoformat()
    with log_path.open("wb") as log_file:
        process = subprocess.Popen(
            [str(binary)],
            cwd=ROOT,
            env=env,
            stdout=log_file,
            stderr=subprocess.STDOUT,
        )
        try:
            deadline = time.monotonic() + 30
            client = None
            while time.monotonic() < deadline:
                client = app_client(process.pid)
                if client is not None:
                    break
                if process.poll() is not None:
                    raise RuntimeError(
                        f"Workbench exited before mapping; log={log_path} exit={process.returncode}"
                    )
                time.sleep(0.1)
            if client is None:
                raise RuntimeError(f"Workbench did not map within 30 s; log={log_path}")
            if client.get("size") != [width, height]:
                raise RuntimeError(
                    f"unexpected client size for {stem}: {client.get('size')}"
                )
            if client.get("xwayland") is not False:
                raise RuntimeError(f"{stem} is not a native Wayland client")
            if client.get("workspace", {}).get("name") != "3":
                raise RuntimeError(f"{stem} is not on the isolated capture workspace")
            frame_line, metrics_line = metric_line(
                log_path, deadline=time.monotonic() + 20
            )
            count_match = re.search(r"samples=(\d+)", metrics_line)
            if count_match is None or int(count_match.group(1)) < 50:
                raise RuntimeError(f"insufficient metric timing samples in {metrics_line}")
            if f"window_logical_px={width}x{height}" not in frame_line:
                raise RuntimeError(f"wrong GPUI window size in {frame_line}")
            meta = {
                "variant": variant,
                "label": label,
                "native_wayland": True,
                "xwayland": False,
                "window_logical_px": [width, height],
                "workspace": "3",
                "pid": process.pid,
                "client_address": client.get("address"),
                "client_origin": client.get("at"),
                "started_utc": started,
                "source_sha256": source_sha,
                "binary_sha256": binary_sha,
                "environment": {
                    "ELECTROCAD_FRAME_PACING_DIAGNOSTICS": "1",
                    "ELECTROCAD_FRAME_PACING_WINDOW_SIZE": f"{width}x{height}",
                    "ELECTROCAD_METRIC_CONSTRUCTION_DIAGNOSTICS": "1",
                },
                "metric_timing_samples": int(count_match.group(1)),
                "frame_diagnostics_line": frame_line,
                "metrics_construction_line": metrics_line,
                "log_file": log_path.name,
            }
            meta_path.write_text(json.dumps(meta, indent=2) + "\n")
            return meta
        finally:
            if process.poll() is None:
                process.terminate()
                try:
                    process.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    process.kill()
                    process.wait(timeout=5)
            time.sleep(0.3)


def snapshot_desktop() -> dict:
    return {
        "workspaces": json.loads(run(["hyprctl", "workspaces", "-j"])),
        "clients": clients(),
        "active_workspace": json.loads(run(["hyprctl", "activeworkspace", "-j"])),
        "active_window": json.loads(run(["hyprctl", "activewindow", "-j"])),
        "cursor": json.loads(run(["hyprctl", "cursorpos", "-j"])),
    }


def restore_desktop(snapshot: dict) -> None:
    try:
        hypr_eval("if ElectroCADMetricConstructionRule then ElectroCADMetricConstructionRule:set_enabled(false) end")
    finally:
        workspace = snapshot["active_workspace"].get("name", "1")
        run(["hyprctl", "dispatch", "workspace", str(workspace)])
        address = snapshot.get("active_window", {}).get("address")
        if address and address != "0x0":
            run(["hyprctl", "dispatch", "focuswindow", f"address:{address}"])
        cursor = snapshot["cursor"]
        hypr_eval(
            "hl.dispatch(hl.dsp.cursor.move({"
            f"x={cursor['x']},y={cursor['y']}}}))"
        )


def verify_desktop_restored(snapshot: dict, final: dict) -> None:
    expected_workspace = snapshot["active_workspace"].get("name")
    actual_workspace = final["active_workspace"].get("name")
    if actual_workspace != expected_workspace:
        raise RuntimeError(
            f"active workspace was not restored: {expected_workspace} -> {actual_workspace}"
        )
    if final["cursor"] != snapshot["cursor"]:
        raise RuntimeError(f"cursor position was not restored: {final['cursor']}")
    expected_address = snapshot.get("active_window", {}).get("address")
    actual_address = final.get("active_window", {}).get("address")
    if expected_address and actual_address != expected_address:
        raise RuntimeError(
            f"focused window was not restored: {expected_address} -> {actual_address}"
        )
    expected_clients = sorted(
        (client.get("class"), client.get("title"), client.get("address"))
        for client in snapshot["clients"]
        if client.get("class") != APP_CLASS
    )
    actual_clients = sorted(
        (client.get("class"), client.get("title"), client.get("address"))
        for client in final["clients"]
        if client.get("class") != APP_CLASS
    )
    if actual_clients != expected_clients:
        raise RuntimeError("non-Workbench desktop clients differ after capture")


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--variant", choices=("vec", "array"), required=True)
    parser.add_argument("--source-sha256", required=True)
    parser.add_argument("--binary-sha256", required=True)
    parser.add_argument(
        "--campaign-order",
        choices=("normal", "reverse"),
        default="normal",
        help=(
            "normal labels warmup/run-XX files (capture Vec then array); "
            "reverse labels reverse-warmup/reverse-run-XX files (capture array then Vec)"
        ),
    )
    parser.add_argument(
        "--output-dir",
        type=Path,
        default=OUT,
        help="evidence output directory (defaults to the directory containing this script)",
    )
    parser.add_argument("--warmup", action="store_true")
    args = parser.parse_args()

    output_dir = args.output_dir.resolve()
    output_dir.mkdir(parents=True, exist_ok=True)
    binary = BINARY.resolve()
    if sha256(binary) != args.binary_sha256:
        raise SystemExit("binary hash mismatch")
    source = ROOT / "prototypes/workbench-ui/src/main.rs"
    if sha256(source) != args.source_sha256:
        raise SystemExit("source hash mismatch")

    initial = snapshot_desktop()
    if any(client.get("class") == APP_CLASS for client in initial["clients"]):
        raise SystemExit("close the existing Workbench before timing capture")
    campaign_name = "reverse" if args.campaign_order == "reverse" else "normal"
    desktop_stem = f"{args.variant}-{campaign_name}-desktop"
    prefix = "reverse-" if args.campaign_order == "reverse" else ""
    labels = [f"{prefix}warmup"] if args.warmup else []
    labels += [
        f"{prefix}run-{index:02d}"
        for index in range(1, MEASURED_REPEATS + 1)
    ]
    planned_paths = [
        output_dir / f"{desktop_stem}-{suffix}.json"
        for suffix in ("before", "after")
    ]
    for width, height in SIZES:
        for label in labels:
            stem = f"{args.variant}-{width}x{height}-{label}"
            planned_paths.extend((output_dir / f"{stem}.json", output_dir / f"{stem}.log"))
    collisions = [path for path in planned_paths if path.exists()]
    if collisions:
        raise SystemExit(
            "preserving existing evidence; output paths already exist: "
            + ", ".join(str(path) for path in collisions)
        )
    (output_dir / f"{desktop_stem}-before.json").write_text(
        json.dumps(initial, indent=2) + "\n"
    )
    try:
        for width, height in SIZES:
            for label in labels:
                meta = capture_run(
                    args.variant,
                    output_dir,
                    binary,
                    width,
                    height,
                    label,
                    args.source_sha256,
                    args.binary_sha256,
                )
                print(
                    f"{args.variant} {width}x{height} {label}: "
                    f"{meta['metrics_construction_line']}"
                )
    finally:
        restore_desktop(initial)
        final = snapshot_desktop()
        (output_dir / f"{desktop_stem}-after.json").write_text(
            json.dumps(final, indent=2) + "\n"
        )
        verify_desktop_restored(initial, final)


if __name__ == "__main__":
    main()
