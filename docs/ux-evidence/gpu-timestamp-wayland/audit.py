#!/usr/bin/env python3
"""Validate the raw paired Wayland GPU timestamp evidence bundle."""
from __future__ import annotations

import hashlib
import json
import math
import re
import statistics
from pathlib import Path

ROOT = Path(__file__).resolve().parent
BINARY_SHA256 = "4d4f67f432e77fe7f32cb19238d3491b22b06ff6d8bc87947eccf5a71b509f4b"
SAMPLE = re.compile(
    r"^\[gpu-timestamp-sample\] index=(\d+) status=(\w+) start_ticks=(\d+) "
    r"end_ticks=(\d+) delta_ticks=(\d+) duration_ns=([\d.]+) "
    r"map_result_observed_latency_us=([\d.]+)$", re.M
)
SUMMARY = re.compile(r"^\[gpu-timestamp-summary\] (.*)$", re.M)
FRAME = re.compile(r"^\[frame-diagnostics\] (.*)$", re.M)
CPU = re.compile(
    r"(cpu_[a-z_]+)\[n=(\d+)\]_ms\[min/mean/p50/p95/max\]="
    r"([\d.]+)/([\d.]+)/([\d.]+)/([\d.]+)/([\d.]+)"
)
ADAPTER = re.compile(
    r'^\[gpu-timestamp-adapter\] name="([^"]+)" backend=(\w+) '
    r'device_type=(\w+) vendor=(\S+) device=(\S+) driver="([^"]*)" '
    r'driver_info="([^"]*)"$', re.M
)
FEATURES = re.compile(
    r"^\[gpu-timestamp-adapter-features\] timestamp_query=(true|false) "
    r"timestamp_query_inside_encoders=(true|false)$", re.M
)


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main() -> None:
    for name in ("activewindow", "activeworkspace", "clients", "monitors", "workspaces"):
        assert (ROOT / f"before-{name}.json").read_bytes() == (ROOT / f"after-{name}.json").read_bytes()
    for name in ("cursor.txt", "hyprland-config.sha256"):
        assert (ROOT / f"before-{name}").read_bytes() == (ROOT / f"after-{name}").read_bytes()
    assert sha256(ROOT / "screen-control-1000.png") == sha256(ROOT / "screen-instrumented-1000.png")
    assert sha256(ROOT / "screen-control-1256.png") == sha256(ROOT / "screen-instrumented-1256.png")

    cpu_runs: dict[tuple[str, str, str], list[float]] = {}
    latencies: list[float] = []
    deltas: list[int] = []
    run_results = []
    metas = sorted(ROOT.glob("run-*.meta.json"))
    assert len(metas) == 16, f"expected 16 measured runs, found {len(metas)}"

    for path in metas:
        meta = json.loads(path.read_text())
        log = (ROOT / meta["log_file"]).read_text()
        client = json.loads((ROOT / meta["client_file"]).read_text())
        width, height = meta["window_logical_px"]
        size = f"{width}x{height}"
        assert meta["native_wayland"] and not meta["xwayland"] and client["xwayland"] is False
        assert client["size"] == meta["window_logical_px"]
        assert meta["binary_sha256"] == BINARY_SHA256

        frame_match = FRAME.search(log)
        assert frame_match, f"missing CPU frame report: {path.name}"
        metrics = {}
        for match in CPU.finditer(frame_match.group(1)):
            key, count, minimum, mean, median, p95, maximum = match.groups()
            assert int(count) == 60
            metrics[key] = float(mean)
            cpu_runs.setdefault((meta["condition"], size, key), []).append(float(mean))
        assert set(metrics) == {
            "cpu_prepare_encode", "cpu_queue_submit_call", "cpu_paint_texture_call",
            "cpu_viewport_draw_total",
        }

        if meta["condition"] == "control":
            assert meta["timestamp_status"] == "not-instrumented"
            assert meta["raw_valid_samples"] == 0
            assert not SUMMARY.search(log) and not SAMPLE.findall(log)
            continue

        adapter = ADAPTER.search(log)
        assert adapter and adapter.groups() == (
            "NVIDIA GeForce RTX 3080", "Vulkan", "DiscreteGpu", "0x10de", "0x2206",
            "NVIDIA", "620.85.02",
        )
        features = FEATURES.search(log)
        assert features and features.groups() == ("true", "true")
        summary_matches = SUMMARY.findall(log)
        assert len(summary_matches) == 1
        summary = summary_matches[0]
        assert "scope=viewport-command-stream-only" in summary
        assert f"status={meta['timestamp_status']} " in summary
        fields = dict(re.findall(
            r"(requested|attempts|valid|skipped_while_mapping|equal_ticks|reversed_ticks|"
            r"unusable_query_pairs|map_errors|poll_errors|timestamp_period_ns)=([\w.]+)",
            summary,
        ))
        assert fields["requested"] == fields["attempts"] == "60"
        assert float(fields["timestamp_period_ns"]) == 1.0
        assert all(fields[key] == "0" for key in (
            "skipped_while_mapping", "equal_ticks", "reversed_ticks", "unusable_query_pairs",
            "map_errors", "poll_errors",
        ))
        samples = SAMPLE.findall(log)
        assert len(samples) == meta["raw_valid_samples"] == int(fields["valid"])
        assert len(samples) == (60 if meta["timestamp_status"] == "complete" else 59)
        indices = []
        for index, status, start, end, delta, duration_ns, latency_us in samples:
            indices.append(int(index))
            start, end, delta = int(start), int(end), int(delta)
            duration_ns, latency_us = float(duration_ns), float(latency_us)
            assert status == "valid" and end > start and end - start == delta
            assert abs(duration_ns - delta * float(fields["timestamp_period_ns"])) <= 0.0005
            assert latency_us >= 0
            deltas.append(delta)
            latencies.append(latency_us)
        assert indices == list(range(1, len(indices) + 1))
        assert meta["timestamp_summary"] in log
        run_results.append({
            "run": path.name.removesuffix(".meta.json"),
            "size": size,
            "status": meta["timestamp_status"],
            "valid_samples": len(samples),
            "unique_delta_ticks": sorted({int(sample[4]) for sample in samples}),
            "map_result_observed_latency_us_median": statistics.median(
                float(sample[6]) for sample in samples
            ),
            "cpu_mean_ms": metrics,
        })

    cpu_summary = {}
    for (condition, size, metric), values in sorted(cpu_runs.items()):
        cpu_summary[f"{condition}/{size}/{metric}"] = {
            "run_count": len(values),
            "median_of_run_means_ms": statistics.median(values),
            "minimum_run_mean_ms": min(values),
            "maximum_run_mean_ms": max(values),
            "run_means_ms": values,
        }
    ordered_latencies = sorted(latencies)
    result = {
        "binary_sha256": BINARY_SHA256,
        "measured_run_count": len(metas),
        "instrumented_valid_sample_count": len(deltas),
        "delta_tick_histogram": {str(t): deltas.count(t) for t in sorted(set(deltas))},
        "map_result_observed_latency_us": {
            "count": len(latencies), "minimum": min(latencies),
            "median": statistics.median(latencies),
            "p95_nearest_rank": ordered_latencies[math.ceil(len(ordered_latencies) * .95) - 1],
            "maximum": max(latencies),
        },
        "cpu_run_means": cpu_summary,
        "runs": run_results,
        "screenshots_identical_by_size": {
            "1000x700": sha256(ROOT / "screen-control-1000.png") == sha256(ROOT / "screen-instrumented-1000.png"),
            "1256x756": sha256(ROOT / "screen-control-1256.png") == sha256(ROOT / "screen-instrumented-1256.png"),
        },
        "desktop_restoration_snapshots_identical": True,
    }
    (ROOT / "audit-results.json").write_text(json.dumps(result, indent=2) + "\n")
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()
