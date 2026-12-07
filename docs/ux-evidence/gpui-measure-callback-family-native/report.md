# Native GPUI callback-family capture on the current Workbench

Date: 2026-12-07

ElectroCAD source: `58e1150d9ac2466d7d55eda1bb521100135556ed` (`Improve compact overflow discoverability`)

Diagnostic patch: SHA-256 `bd7808d405e7f5a5552d23b64502bb361aafcf09a0d826ca4366693543862ab5`

Debug binary: SHA-256 `303ab235e6d1ec3bae75ab1c565ea350e164af176bb14454070a094659878ea5`

## Scope and setup

This capture measures GPUI CPU wall time around the Workbench root prepaint and measured-layout callback union. It uses the temporary profiler-gated family diagnostic port that was independently source-reviewed against current main; see the [current-source port review report](../gpui-measure-callback-family-current-port/report.md). The diagnostic patch remains temporary and adds profiler-only fields to public `DrawPhases`; this capture does not approve that API change or a maintained GPUI fork.

The native environment was Hyprland 0.57.2 on Wayland, with `xwayland=false` verified on every Workbench window. The monitor was HDMI-A-1 at 3840×2160, 30 Hz, scale 1. The active GPU was an NVIDIA GA102 GeForce RTX 3080. The tested floating client sizes were exactly 1000×700 and 1256×756. Project/run inputs were not edited during the fixed-scene continuous-redraw workload.

Each size had one separate 3 s warmup process, excluded from the measured set. Each of the 16 measured processes ran the same 3 s diagnostic window. The timer starts on that process's first render, so each measured run includes its own startup frames; the diagnostic has no within-process warmup discard. Profiler instrumentation stayed on in both conditions. The `instrumented` condition enabled `ELECTROCAD_GPUI_PREPAINT_DIAGNOSTICS`; the `control` condition left that gate off.

The diagnostic retains at most 60 root-prepaint samples per process. One 1256×756 instrumented run produced 59 valid samples before its 3 s window ended. Its 59 records are retained as run 02 and included; they have zero unavailable samples and zero closure mismatches. All other instrumented runs have 60 samples. The first runner stopped on a strict-60 assertion; the captured 59-sample data were preserved, the missing 1256×756 runs were collected, and the runner was then made resumable and tolerant of 59–60. See [capture continuation notes](capture-continuation.txt) and the retained [initial runner failure log](runner-initial-attempt-failed-n59.log). A later retry of 1256×756 instrumented run 02 was not retained and is not included in any summary.

## Results

All timings below are CPU wall-time measurements, in milliseconds. For whole draw-phase prepaint and callback-family values, the table reports the average of the four run-level means, the range of those four run means, and the average of the four run-level p50 and p95 values. These are summaries of per-run distributions, not pooled percentiles across raw per-sample data; the instrumentation emits only per-run aggregates. Full per-run values are in [metrics-per-run.csv](metrics-per-run.csv), and aggregates are in [summary.json](summary.json).

| Client | Condition | Draw-phase prepaint mean (avg of run means; run-mean range) | Avg run p50 | Avg run p95 | Root callback samples / dropped / unavailable |
|---|---|---:|---:|---:|---:|
| 1000×700 | profiler control | 26.400 (25.905–26.731) | 25.765 | 26.914 | 0 / 0 / 256 |
| 1000×700 | instrumented | 26.771 (26.245–27.130) | 26.205 | 26.678 | 240 / 14 / 0 |
| 1256×756 | profiler control | 27.086 (26.458–27.451) | 26.414 | 26.897 | 0 / 0 / 244 |
| 1256×756 | instrumented | 27.560 (27.328–27.909) | 26.826 | 27.490 | 239 / 0 / 0 |

In controls, root callback-family records are unavailable by design because the diagnostic gate is off; the nonzero unavailable count reflects frames with that gate disabled, not missing control runs. Controls still report GPUI draw-phase prepaint timing. The instrumented 1000×700 condition retained 60 samples in each run and dropped 14 later samples after the cap. The 1256×756 condition retained 60, 59, 60, and 60 samples.

The instrumented root-level decomposition is:

| Client | Whole root prepaint mean (avg of run means) | Avg run p50 | Avg run p95 | Largest per-run max | Root `compute_layout` mean | Measured-callback union mean |
|---|---:|---:|---:|---:|---:|---:|
| 1000×700 | 26.798 ms | 26.198 ms | 26.678 ms | 63.630 ms | 25.225 ms | 10.928 ms |
| 1256×756 | 27.560 ms | 26.826 ms | 27.490 ms | 68.405 ms | 25.898 ms | 11.336 ms |

Controls intentionally have no root-level family or same-sample root breakdown; compare their draw-phase prepaint values in the first table. Since every measured callback in the instrumented scene was Text and the closure residual was zero, the callback-union statistics equal the Text row values below.

| Client | Family | Invocations across retained samples | Mean duration (avg of run means) | Avg run p50 | Avg run p95 | Largest per-run max |
|---|---|---:|---:|---:|---:|---:|
| 1000×700 | Text | 193,664 | 10.928 ms | 10.381 ms | 10.566 ms | 46.775 ms |
| 1000×700 | List | 0 | 0 ms | 0 ms | 0 ms | 0 ms |
| 1000×700 | UniformList | 0 | 0 ms | 0 ms | 0 ms | 0 ms |
| 1000×700 | Other | 0 | 0 ms | 0 ms | 0 ms | 0 ms |
| 1256×756 | Text | 199,553 | 11.336 ms | 10.644 ms | 10.959 ms | 51.113 ms |
| 1256×756 | List | 0 | 0 ms | 0 ms | 0 ms | 0 ms |
| 1256×756 | UniformList | 0 | 0 ms | 0 ms | 0 ms | 0 ms |
| 1256×756 | Other | 0 | 0 ms | 0 ms | 0 ms | 0 ms |

There were 240 closure samples at 1000×700 and 239 at 1256×756. Every retained sample had a zero-nanosecond reported family-sum residual; mismatches and checked-sum overflows were zero. Nested callback invocations were zero in all instrumented runs. In this fixed Workbench scene, measured callbacks were all classified as Text: 806.9 invocations per retained sample at 1000×700 and 835.4 at 1256×756. This does not account for cached Text work that bypasses measured callbacks, or List/UniformList `Auto` sizing paths that use ordinary layout requests.

The descriptive difference in whole draw-phase prepaint mean was +0.371 ms (1.4%) for instrumented versus control at 1000×700, and +0.475 ms (1.8%) at 1256×756. These differences are comparable to the run-to-run ranges and are not causal instrumentation-overhead estimates; native scheduling varied across four runs per condition. The family attribution is also not exclusive self time: it assigns nested elapsed time to the outermost callback and includes GPUI context-wrapper time. No optimization conclusion follows from this attribution alone.

The capture reports no GPU execution duration and no compositor presentation timestamp. Viewport CPU timings are also not GPU measurements. The measured callback family covers only the explicitly tagged measured-layout call sites in the pinned GPUI source.

## Reproduction and state restoration

The diagnostic patch and its source semantics are documented in the [current-source port report](../gpui-measure-callback-family-current-port/report.md); the exact patch is [combined-temporary-source.patch](../gpui-measure-callback-family-scout/combined-temporary-source.patch). Per-run raw logs and exact Wayland client metadata are `run-{condition}-{size}-{index}.log` and matching `-client.json` / `.meta.json` files. The capture runner is [capture_runs.py](capture_runs.py); its resumable skip path was checked offline with a mock and is recorded in [runner-resume-offline-check.log](runner-resume-offline-check.log). The actual capture was run through Hyprland; it was not run under X11.

Before/after JSON snapshots show the same single Ghostty client, workspace, monitor mode, and active window. The cursor remained at `(493,491)`, Hyprland config hashes match, and the transient window rule was disabled. See [restoration-check.txt](restoration-check.txt), the before/after snapshots, and the config hashes in this directory. The offline resume check used a mocked `hyprctl` and did not change the desktop.

## Limits

- Four runs per condition/size are descriptive samples from one Linux workstation, one NVIDIA adapter, one 30 Hz monitor, and scale 1.
- Startup frames are included independently in each measured process; the separate warmups do not warm per-process GPUI caches.
- The source patch's nested mixed-family GPUI unit test is present but was not run; the normalized registry crate test target lacks the required upstream test harness/assets, as described by the port report.
- The diagnostic uses a fixed 3 s window and may retain 59 or 60 samples at these frame rates.
- Family timings include GPUI callback wrapper/context work and cannot identify individual text nodes or Taffy layout contributors.
- GPU execution time, compositor presentation time, physical input effects, and other display scales/adapters were not measured.
