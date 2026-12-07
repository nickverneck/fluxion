#!/usr/bin/env python3
"""Parse per-process aggregate records from the callback-family capture logs."""
from __future__ import annotations
import csv
import json
import re
import statistics
from pathlib import Path

EVIDENCE = Path(__file__).resolve().parent
TOKEN = re.compile(r"(?:^| )([A-Za-z0-9_]+)=([^ ]+)")
SUMMARY = re.compile(r"([^ ]+)\[n=(\d+)\]_ms\[mean/p50/p95/max\]=([0-9.]+)/([0-9.]+)/([0-9.]+)/([0-9.]+)")


def parse_log(path: Path) -> dict:
    report = next(line for line in path.read_text(errors="replace").splitlines() if line.startswith("[gpui-frame-pacing]"))
    tokens = dict(TOKEN.findall(report))
    summaries = {}
    for match in SUMMARY.finditer(report):
        name, n, mean, p50, p95, maximum = match.groups()
        summaries[name] = {"n": int(n), "mean_ms": float(mean), "p50_ms": float(p50), "p95_ms": float(p95), "max_ms": float(maximum)}
        if name.startswith("gpui_"):
            summaries[name[5:]] = summaries[name]
    match = re.search(r"refresh_ms=([0-9.]+):frames_drawn=(\d+),frames_on_time=(\d+),frames_late=(\d+),missed_refreshes=(\d+),frames_unmeasured=(\d+)", report)
    refresh = None if not match else {
        "refresh_ms": float(match.group(1)),
        "frames_drawn": int(match.group(2)),
        "frames_on_time": int(match.group(3)),
        "frames_late": int(match.group(4)),
        "missed_refreshes": int(match.group(5)),
        "frames_unmeasured": int(match.group(6)),
    }
    match = re.search(r"gpui_root_measure_callback_family_closure\[n=(\d+)\]_residual_ns\[mean/max\]=([0-9.]+)/([0-9]+)", report)
    closure = None if not match else {"n": int(match.group(1)), "mean_residual_ns": float(match.group(2)), "max_residual_ns": int(match.group(3))}
    tokens_int = {}
    for key, value in tokens.items():
        try:
            tokens_int[key] = int(value)
        except ValueError:
            pass
    return {
        "file": path.name,
        "condition": path.name.split("-")[1],
        "size": int(path.name.split("-")[2]),
        "run": int(path.stem.rsplit("-", 1)[1]),
        "tokens": tokens,
        "integer_tokens": tokens_int,
        "summaries": summaries,
        "closure": closure,
        "refresh": refresh,
        "report": report,
    }


def stats(values: list[float]) -> dict:
    return {
        "mean": statistics.fmean(values),
        "median": statistics.median(values),
        "min": min(values),
        "max": max(values),
        "range": max(values) - min(values),
    }


def group_summary(rows: list[dict], metric: str) -> dict:
    samples = [row["summaries"][metric] for row in rows if metric in row["summaries"]]
    result = {
        "n_runs": len(samples),
        "n_per_run": sorted({sample["n"] for sample in samples}),
    }
    for key in ("mean", "p50", "p95", "max"):
        values = [sample[f"{key}_ms"] for sample in samples]
        result[key] = stats(values) if values else None
    return result


rows = []
for path in sorted(EVIDENCE.glob("run-*-*.log")):
    if path.name.startswith("run-warmup"):
        continue
    rows.append(parse_log(path))
rows.sort(key=lambda row: (row["size"], row["condition"], row["run"]))
expected = {(condition, size) for condition in ("control", "instrumented") for size in (1000, 1256)}
for condition, size in expected:
    cell = [r for r in rows if r["condition"] == condition and r["size"] == size]
    if len(cell) != 4:
        raise SystemExit(f"expected 4 measured rows for {condition}/{size}; got {len(cell)}")

csv_path = EVIDENCE / "metrics-per-run.csv"
columns = [
    "condition", "size", "run", "elapsed_ms", "redraw_requests",
    "draw_prepaint_n", "draw_prepaint_mean_ms", "draw_prepaint_p50_ms", "draw_prepaint_p95_ms", "draw_prepaint_max_ms",
    "root_prepaint_samples", "root_prepaint_dropped", "root_prepaint_unavailable",
    "root_prepaint_mean_ms", "root_prepaint_p50_ms", "root_prepaint_p95_ms", "root_prepaint_max_ms",
    "layout_mean_ms", "layout_p50_ms", "layout_p95_ms", "layout_max_ms",
    "callback_union_mean_ms", "callback_union_p50_ms", "callback_union_p95_ms", "callback_union_max_ms",
    "text_invocations", "text_mean_ms", "text_p50_ms", "text_p95_ms", "text_max_ms",
    "list_invocations", "list_mean_ms", "list_p50_ms", "list_p95_ms", "list_max_ms",
    "uniform_list_invocations", "uniform_list_mean_ms", "uniform_list_p50_ms", "uniform_list_p95_ms", "uniform_list_max_ms",
    "other_invocations", "other_mean_ms", "other_p50_ms", "other_p95_ms", "other_max_ms",
    "closure_n", "closure_mean_residual_ns", "closure_max_residual_ns", "closure_mismatches", "closure_overflows",
    "callbacks_total", "nested_callbacks_total", "frames_drawn", "frames_on_time", "frames_late", "missed_refreshes",
]
with csv_path.open("w", newline="") as f:
    writer = csv.DictWriter(f, fieldnames=columns)
    writer.writeheader()
    for row in rows:
        t, s, cl, ref = row["tokens"], row["summaries"], row["closure"] or {}, row["refresh"] or {}
        d = {
            "condition": row["condition"], "size": row["size"], "run": row["run"],
            "elapsed_ms": t.get("elapsed_ms"), "redraw_requests": t.get("redraw_requests"),
            "root_prepaint_samples": t.get("gpui_root_prepaint_samples"),
            "root_prepaint_dropped": t.get("gpui_root_prepaint_samples_dropped"),
            "root_prepaint_unavailable": t.get("gpui_root_prepaint_samples_unavailable"),
            "closure_n": cl.get("n"), "closure_mean_residual_ns": cl.get("mean_residual_ns"),
            "closure_max_residual_ns": cl.get("max_residual_ns"),
            "closure_mismatches": t.get("gpui_root_measure_callback_family_closure_mismatch_samples"),
            "closure_overflows": t.get("gpui_root_measure_callback_family_closure_overflow_samples"),
            "callbacks_total": t.get("gpui_root_measure_callback_invocations"),
            "nested_callbacks_total": t.get("gpui_root_measure_callback_nested_invocations"),
            "frames_drawn": ref.get("frames_drawn"), "frames_on_time": ref.get("frames_on_time"),
            "frames_late": ref.get("frames_late"), "missed_refreshes": ref.get("missed_refreshes"),
        }
        for prefix, name in [
            ("draw_prepaint", "draw_phase_prepaint"),
            ("root_prepaint", "window_prepaint_same_sample"),
            ("layout", "root_compute_layout"),
            ("callback_union", "root_measure_callback_duration"),
            ("text", "root_measure_callback_family_text_duration"),
            ("list", "root_measure_callback_family_list_duration"),
            ("uniform_list", "root_measure_callback_family_uniform_list_duration"),
            ("other", "root_measure_callback_family_other_duration"),
        ]:
            if name in s:
                for key in ("mean_ms", "p50_ms", "p95_ms", "max_ms"):
                    d[f"{prefix}_{key}"] = s[name][key]
                if prefix == "draw_prepaint":
                    d["draw_prepaint_n"] = s[name]["n"]
        for family in ("text", "list", "uniform_list", "other"):
            d[f"{family}_invocations"] = t.get(f"gpui_root_measure_callback_family_{family}_invocations")
        writer.writerow(d)

summary = {"measured_runs": len(rows), "cells": {}}
for condition, size in sorted(expected, key=lambda x: (x[1], x[0])):
    cell = [r for r in rows if r["condition"] == condition and r["size"] == size]
    summary["cells"][f"{condition}-{size}"] = {
        "runs": [r["file"] for r in cell],
        "root_prepaint_samples_total": sum(r["integer_tokens"].get("gpui_root_prepaint_samples", 0) for r in cell),
        "root_prepaint_dropped_total": sum(r["integer_tokens"].get("gpui_root_prepaint_samples_dropped", 0) for r in cell),
        "root_prepaint_unavailable_total": sum(r["integer_tokens"].get("gpui_root_prepaint_samples_unavailable", 0) for r in cell),
        "callback_closure_samples": sum((r["closure"] or {}).get("n", 0) for r in cell),
        "callback_closure_mismatches": sum(r["integer_tokens"].get("gpui_root_measure_callback_family_closure_mismatch_samples", 0) for r in cell),
        "root_draw_prepaint": group_summary(cell, "draw_phase_prepaint"),
        "root_measured_prepaint": group_summary(cell, "window_prepaint_same_sample"),
        "root_layout_compute": group_summary(cell, "root_compute_layout"),
        "callback_union": group_summary(cell, "root_measure_callback_duration"),
        "families": {},
        "draws": {
            "redraw_requests_total": sum(r["integer_tokens"].get("redraw_requests", 0) for r in cell),
            "frames_drawn_total": sum((r["refresh"] or {}).get("frames_drawn", 0) for r in cell),
            "frames_on_time_total": sum((r["refresh"] or {}).get("frames_on_time", 0) for r in cell),
            "frames_late_total": sum((r["refresh"] or {}).get("frames_late", 0) for r in cell),
            "missed_refreshes_total": sum((r["refresh"] or {}).get("missed_refreshes", 0) for r in cell),
        },
    }
    for family in ("text", "list", "uniform_list", "other"):
        name = f"root_measure_callback_family_{family}_duration"
        samples = [r["summaries"][name] for r in cell if name in r["summaries"]]
        summary["cells"][f"{condition}-{size}"]["families"][family] = {
            "invocations_total": sum(r["integer_tokens"].get(f"gpui_root_measure_callback_family_{family}_invocations", 0) for r in cell),
            "per_run_invocations": [r["integer_tokens"].get(f"gpui_root_measure_callback_family_{family}_invocations", 0) for r in cell],
            "n_per_run_samples": sorted({s["n"] for s in samples}),
            "mean_ms_across_run_means": statistics.fmean(s["mean_ms"] for s in samples) if samples else None,
            "mean_run_p50_ms": statistics.fmean(s["p50_ms"] for s in samples) if samples else None,
            "run_p50_ms_min_max": [min(s["p50_ms"] for s in samples), max(s["p50_ms"] for s in samples)] if samples else None,
            "mean_run_p95_ms": statistics.fmean(s["p95_ms"] for s in samples) if samples else None,
            "run_p95_ms_min_max": [min(s["p95_ms"] for s in samples), max(s["p95_ms"] for s in samples)] if samples else None,
            "max_observed_run_max_ms": max(s["max_ms"] for s in samples) if samples else None,
        }

for size in (1000, 1256):
    inst = summary["cells"][f"instrumented-{size}"]["root_draw_prepaint"]["mean"]["mean"]
    ctrl = summary["cells"][f"control-{size}"]["root_draw_prepaint"]["mean"]["mean"]
    delta = inst - ctrl
    summary["cells"][f"instrumentation_comparison-{size}"] = {
        "instrumented_draw_prepaint_average_of_run_means_ms": inst,
        "control_draw_prepaint_average_of_run_means_ms": ctrl,
        "difference_ms": delta,
        "difference_percent": delta / ctrl * 100.0,
        "interpretation": "descriptive matched-run difference; not a causal estimate because there are four runs per condition and native scheduling varies",
    }
(EVIDENCE / "summary.json").write_text(json.dumps(summary, indent=2, sort_keys=True) + "\n")
print(json.dumps(summary, indent=2, sort_keys=True))
