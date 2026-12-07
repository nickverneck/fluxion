#!/usr/bin/env python3
"""Validate and summarize a completed 4 s native Wayland capture cohort."""
from __future__ import annotations

import json
import re
from collections import defaultdict
from pathlib import Path
from statistics import median

from native_capture_runs import (
    BINARY,
    BINARY_SHA256,
    COMBINED_PATCH_SHA256,
    GPUI_PATCH_SHA256,
    sha256_file,
    validate_instrumented_report,
)

EVIDENCE = Path(__file__).resolve().parent
APP_PATCH_SHA256 = "02c200eb7f63584923d0175e3168306f6ec4f53e7fb4150c374faedbbe3f95be"
SOURCE_COMMIT = "058a8efdda127c1383c7f0ba0989b12f942715a2"
MEASURED_RUNS_PER_CONDITION = 4


def integer(report: str, name: str) -> int:
    match = re.search(re.escape(name) + r"=(\d+)", report)
    if match is None:
        raise RuntimeError(f"missing summary field {name}")
    return int(match.group(1))


def sample_count(report: str, name: str) -> int:
    match = re.search(re.escape(name) + r"\[n=(\d+)\]", report)
    if match is None:
        raise RuntimeError(f"missing sample count for {name}")
    return int(match.group(1))


def distribution(report: str, name: str, labels: tuple[str, ...]) -> dict[str, float | int]:
    pattern = re.escape(name) + r"\[n=(\d+)\]_ms\[" + "/".join(labels) + r"\]=([0-9./]+)"
    match = re.search(pattern, report)
    if match is None:
        raise RuntimeError(f"missing distribution {name}")
    values = [float(value) for value in match.group(2).split("/")]
    if len(values) != len(labels):
        raise RuntimeError(f"wrong distribution width for {name}")
    return {"n": int(match.group(1)), **dict(zip(labels, values, strict=True))}


def contributors(report: str) -> list[dict[str, object]]:
    pattern = re.compile(
        r"gpui_text_measure_(direct_text_id|keyed_ancestor_group)_([0-9a-f]{16})_([0-9a-f]{16})"
        r"\[invocations=(\d+),frames=(\d+)\]_frame_total_ms"
        r"\[mean/p50/p95/max\]=([0-9.]+)/([0-9.]+)/([0-9.]+)/([0-9.]+)"
    )
    rows = [
        {
            "kind": match.group(1),
            "opaque_id": f"{match.group(2)}_{match.group(3)}",
            "invocations": int(match.group(4)),
            "frames": int(match.group(5)),
            "mean_ms": float(match.group(6)),
            "p50_ms": float(match.group(7)),
            "p95_ms": float(match.group(8)),
            "max_ms": float(match.group(9)),
        }
        for match in pattern.finditer(report)
    ]
    expected = integer(report, "gpui_text_measure_contributor_ids")
    if len(rows) != expected:
        raise RuntimeError(f"parsed {len(rows)} contributors but summary declares {expected}")
    return rows


def parse_run(meta_path: Path) -> dict[str, object]:
    meta = json.loads(meta_path.read_text())
    label = meta_path.name.removeprefix("run-").removesuffix(".meta.json")
    log_path = EVIDENCE / meta["log_file"]
    client_path = EVIDENCE / meta["client_file"]
    client = json.loads(client_path.read_text())
    lines = [
        line
        for line in log_path.read_text(errors="replace").splitlines()
        if line.startswith("[gpui-frame-pacing]")
    ]
    if len(lines) != 1:
        raise RuntimeError(f"{label}: expected one diagnostic summary line")
    report = lines[0]
    width, height = meta["window_logical_px"]
    if f"window_logical_px={width}x{height}" not in report:
        raise RuntimeError(f"{label}: logical size mismatch")
    if (
        client.get("size") != [width, height]
        or client.get("xwayland") is not False
        or client.get("class") != "com.electrocad.workbench"
        or client.get("pid") != meta.get("process_pid")
        or client.get("floating") is not True
    ):
        raise RuntimeError(f"{label}: client is not the requested native Wayland size")
    if meta.get("native_wayland") is not True:
        raise RuntimeError(f"{label}: metadata does not identify native Wayland")
    expected_hashes = {
        "binary_sha256": BINARY_SHA256,
        "observed_binary_sha256": BINARY_SHA256,
        "gpui_patch_sha256": GPUI_PATCH_SHA256,
        "app_patch_sha256": APP_PATCH_SHA256,
        "combined_patch_sha256": COMBINED_PATCH_SHA256,
        "electrocad_base_commit": SOURCE_COMMIT,
        "diagnostic_duration_seconds": 4,
        "session_type": "wayland",
        "wayland_display": "wayland-1",
    }
    for key, expected in expected_hashes.items():
        if meta.get(key) != expected:
            raise RuntimeError(f"{label}: {key} does not match the reviewed cohort")

    condition = meta["condition"]
    samples = integer(report, "gpui_root_prepaint_samples")
    dropped = integer(report, "gpui_root_prepaint_samples_dropped")
    if meta.get("root_prepaint_samples") != samples or meta.get("root_prepaint_samples_dropped") != dropped:
        raise RuntimeError(f"{label}: sample counts differ between metadata and log")
    if condition == "instrumented":
        validated_samples, validated_drops = validate_instrumented_report(report)
        if (validated_samples, validated_drops) != (samples, dropped):
            raise RuntimeError(f"{label}: instrumented validation returned unexpected sample counts")
        attribution = {
            "contributor_ids": integer(report, "gpui_text_measure_contributor_ids"),
            "direct_text_id_invocations": integer(report, "gpui_text_measure_direct_text_id_invocations"),
            "keyed_ancestor_group_invocations": integer(report, "gpui_text_measure_keyed_ancestor_group_invocations"),
            "unlabelled_invocations": integer(report, "gpui_text_measure_unlabelled_invocations"),
            "gpui_overflow_invocations": integer(report, "gpui_text_measure_gpui_overflow_invocations"),
            "capture_overflow_invocations": integer(report, "gpui_text_measure_capture_overflow_invocations"),
            "primary_hash_collision_discoveries": integer(report, "gpui_text_measure_primary_hash_collision_discoveries"),
            "contributors": contributors(report),
        }
    else:
        if samples != 0 or dropped != 0:
            raise RuntimeError(f"{label}: control/warmup unexpectedly retained root attribution samples")
        attribution = None

    text_family_duration = (
        distribution(
            report, "gpui_root_measure_callback_family_text_duration", ("mean", "p50", "p95", "max")
        )
        if condition == "instrumented"
        else None
    )
    root_compute_layout = (
        distribution(report, "gpui_root_compute_layout", ("mean", "p50", "p95", "max"))
        if condition == "instrumented"
        else None
    )
    return {
        "label": label,
        "condition": condition,
        "size": f"{width}x{height}",
        "samples": samples,
        "dropped": dropped,
        "unavailable": integer(report, "gpui_root_prepaint_samples_unavailable"),
        "text_closure_samples": sample_count(report, "gpui_text_measure_attribution_closure") if condition == "instrumented" else None,
        "root_closure_samples": sample_count(report, "gpui_root_measure_callback_family_closure"),
        "root_closure_overflow_samples": integer(report, "gpui_root_measure_callback_family_closure_overflow_samples"),
        "root_closure_mismatch_samples": integer(report, "gpui_root_measure_callback_family_closure_mismatch_samples"),
        "text_closure_mismatch_samples": integer(report, "gpui_text_measure_attribution_closure_mismatch_samples") if condition == "instrumented" else None,
        "text_family_duration_ms": text_family_duration,
        "root_compute_layout_ms": root_compute_layout,
        "window_draw_ms": distribution(report, "gpui_window_draw_wall_time=window_draw", ("min", "mean", "p50", "p95", "max")),
        "draw_request_layout_ms": distribution(report, "gpui_draw_phase_request_layout", ("mean", "p50", "p95", "max")),
        "draw_prepaint_ms": distribution(report, "gpui_draw_phase_prepaint", ("mean", "p50", "p95", "max")),
        "draw_paint_ms": distribution(report, "gpui_draw_phase_paint", ("mean", "p50", "p95", "max")),
        "attribution": attribution,
    }


def summarize() -> dict[str, object]:
    if sha256_file(BINARY) != BINARY_SHA256:
        raise RuntimeError("current diagnostic binary differs from the reviewed capture binary")
    meta_paths = sorted(EVIDENCE.glob("run-*.meta.json"))
    runs = [parse_run(path) for path in meta_paths]
    expected_counts = {
        ("warmup", "1000x700"): 1,
        ("warmup", "1256x756"): 1,
        ("control", "1000x700"): MEASURED_RUNS_PER_CONDITION,
        ("instrumented", "1000x700"): MEASURED_RUNS_PER_CONDITION,
        ("control", "1256x756"): MEASURED_RUNS_PER_CONDITION,
        ("instrumented", "1256x756"): MEASURED_RUNS_PER_CONDITION,
    }
    observed_counts: dict[tuple[str, str], int] = defaultdict(int)
    for run in runs:
        key = (str(run["condition"]), str(run["size"]))
        observed_counts[key] += 1
    if dict(observed_counts) != expected_counts:
        raise RuntimeError(f"cohort is incomplete or duplicated: {dict(observed_counts)}")

    groups: list[dict[str, object]] = []
    for size in ("1000x700", "1256x756"):
        for condition in ("control", "instrumented"):
            selected = [run for run in runs if run["size"] == size and run["condition"] == condition]
            text_means = [run["text_family_duration_ms"]["mean"] for run in selected if run["text_family_duration_ms"] is not None]
            compute_means = [run["root_compute_layout_ms"]["mean"] for run in selected if run["root_compute_layout_ms"] is not None]
            draw_means = [run["window_draw_ms"]["mean"] for run in selected]
            draw_prepaint_means = [run["draw_prepaint_ms"]["mean"] for run in selected]
            groups.append(
                {
                    "size": size,
                    "condition": condition,
                    "run_count": len(selected),
                    "retained_root_sample_counts": [run["samples"] for run in selected],
                    "post_cap_dropped_counts": [run["dropped"] for run in selected],
                    "median_per_run_text_family_mean_ms": median(text_means) if text_means else None,
                    "range_per_run_text_family_mean_ms": [min(text_means), max(text_means)] if text_means else None,
                    "median_per_run_root_compute_layout_mean_ms": median(compute_means) if compute_means else None,
                    "median_per_run_window_draw_mean_ms": median(draw_means),
                    "median_per_run_draw_prepaint_mean_ms": median(draw_prepaint_means),
                }
            )

    top_contributors: dict[str, list[dict[str, object]]] = {}
    for size in ("1000x700", "1256x756"):
        selected = [
            run
            for run in runs
            if run["size"] == size and run["condition"] == "instrumented"
        ]
        by_id: dict[tuple[str, str], list[dict[str, object]]] = defaultdict(list)
        for run in selected:
            for contributor in run["attribution"]["contributors"]:
                by_id[(contributor["kind"], contributor["opaque_id"])].append(contributor)
        ranked = []
        for (kind, opaque_id), entries in by_id.items():
            means = [entry["mean_ms"] for entry in entries]
            ranked.append(
                {
                    "kind": kind,
                    "opaque_id": opaque_id,
                    "runs_present": len(entries),
                    "median_per_run_frame_mean_ms": median(means),
                    "range_per_run_frame_mean_ms": [min(means), max(means)],
                    "median_invocations_per_run": median([entry["invocations"] for entry in entries]),
                }
            )
        top_contributors[size] = sorted(
            ranked,
            key=lambda item: (-item["median_per_run_frame_mean_ms"], item["opaque_id"]),
        )[:10]

    return {
        "cohort": {
            "capture_window_seconds": 4,
            "binary_sha256": BINARY_SHA256,
            "gpui_patch_sha256": GPUI_PATCH_SHA256,
            "app_patch_sha256": APP_PATCH_SHA256,
            "combined_patch_sha256": COMBINED_PATCH_SHA256,
            "warmups_excluded": 2,
            "measured_runs": 16,
            "sizes": ["1000x700", "1256x756"],
            "summary_basis": "aggregate diagnostic output; per-contributor median/range are calculated across run-level per-frame mean durations, without a per-sample time series",
        },
        "runs": runs,
        "groups": groups,
        "top_contributors": top_contributors,
    }


def write_markdown(summary: dict[str, object]) -> None:
    lines = [
        "# Native Wayland capture summary",
        "",
        "This summary uses aggregate diagnostic output only. The cohort has two excluded warmups and four control plus four instrumented measured processes per size. Contributor values are medians/ranges across per-run per-frame mean durations; they are not pooled samples or exclusive self-time. The hashed identities are opaque; no reverse lookup or text is present.",
        "",
        "## Matched-run context",
        "",
        "| Size | Condition | Runs | Retained root samples | Post-cap drops | Median run mean, window draw (ms) | Median run mean, draw prepaint (ms) | Median run mean, Text callback family (ms) | Range (ms) | Median run mean, root compute layout (ms) |",
        "|---|---|---:|---|---|---:|---:|---:|---:|---:|",
    ]
    for group in summary["groups"]:
        sample_counts = ", ".join(str(value) for value in group["retained_root_sample_counts"])
        dropped_counts = ", ".join(str(value) for value in group["post_cap_dropped_counts"])
        text_median = group["median_per_run_text_family_mean_ms"]
        root_mean = group["median_per_run_root_compute_layout_mean_ms"]
        if text_median is None:
            text_median_text, range_text, root_mean_text = "n/a (not instrumented)", "n/a", "n/a"
        else:
            low, high = group["range_per_run_text_family_mean_ms"]
            text_median_text = f"{text_median:.3f}"
            range_text = f"{low:.3f}–{high:.3f}"
            root_mean_text = f"{root_mean:.3f}"
        lines.append(
            f"| {group['size']} | {group['condition']} | {group['run_count']} | {sample_counts} | {dropped_counts} | {group['median_per_run_window_draw_mean_ms']:.3f} | {group['median_per_run_draw_prepaint_mean_ms']:.3f} | {text_median_text} | {range_text} | {root_mean_text} |"
        )
    lines.extend(
        [
            "",
            "Text callback-family timing is CPU wall time under GPUI's outermost-callback union convention and is available only for the instrumented group. Window draw and draw-phase timings are context; they do not establish total application cost or a whole-app bottleneck. Post-cap drops are reported only after all 60 retained slots are occupied.",
            "",
        ]
    )
    for size, entries in summary["top_contributors"].items():
        lines.extend(
            [
                f"## Largest attributed callback groups at {size}",
                "",
                "| Kind | Opaque ID | Runs present | Median per-run frame mean (ms) | Range (ms) | Median invocations per run |",
                "|---|---|---:|---:|---:|---:|",
            ]
        )
        for entry in entries:
            low, high = entry["range_per_run_frame_mean_ms"]
            lines.append(
                f"| {entry['kind']} | `{entry['opaque_id']}` | {entry['runs_present']} | {entry['median_per_run_frame_mean_ms']:.3f} | {low:.3f}–{high:.3f} | {entry['median_invocations_per_run']:.0f} |"
            )
        lines.append("")
    lines.append("Acceptance gates passed for each instrumented run: 59–60 retained samples, closure coverage, no unavailable samples, and zero closure mismatches. Detailed per-run aggregates and raw logs remain alongside this summary.")
    (EVIDENCE / "capture-summary.md").write_text("\n".join(lines) + "\n")


if __name__ == "__main__":
    result = summarize()
    (EVIDENCE / "capture-summary.json").write_text(json.dumps(result, indent=2) + "\n")
    write_markdown(result)
    print(f"validated {len(result['runs'])} runs; wrote aggregate summary")
