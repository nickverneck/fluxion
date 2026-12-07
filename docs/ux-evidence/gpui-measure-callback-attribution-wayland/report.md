# GPUI root compute-layout measure-callback attribution

**Date:** 2026-12-07  
**Status:** Four final-label instrumented captures and four instrumentation-off controls completed. The temporary detached worktree is retained for independent source review.

## Scope and setup

This diagnostic starts from pushed commit `83c17c5139b1c95751d4014cc4bd7d955639b9a8` in the disposable detached worktree `/tmp/electrocad-gpui-measure-callback-worktree`. It copied pinned `bite-gp-authoring 1.25.203` from the Cargo registry into `target/gpui-prepaint-temp/bite-gp-authoring-1.25.203`, applied the earlier reviewed root-prepaint instrumentation, and extended it with measured-layout callback timing. The Workbench manifest, lockfile, and source changes are local to this detached worktree. The exact source and app patch is `temporary-source.patch`; a fresh copy of the pinned source and base app accepted the patch and byte-matched the measured files (`patch-verification.txt`).

The Workbench used Rust 1.97.1, a separate target directory at `/tmp/electrocad-gpui-measure-callback-target`, and GPUI/Bite 1.25.203. The debug attribution opt-in was `ELECTROCAD_GPUI_PREPAINT_DIAGNOSTICS=1`; the Workbench's fixed-scene recorder used `ELECTROCAD_FRAME_PACING_DIAGNOSTICS=1`. The UI repeatedly redrew an unchanged Battery scene for up to three seconds. No pointer input occurred while any run was sampling. Each instrumented run retained at most 60 valid root-prepaint samples and emitted its summary after collection; there was no per-frame file or console output.

Captures ran natively on Hyprland 0.57.2 over `WAYLAND_DISPLAY=wayland-1`. HDMI-A-1 was temporarily set to 1920×1080@60, scale 1, to frame the two floating client sizes. The original config was snapshotted, then a temporary floating rule for `com.electrocad.workbench` was appended and loaded. The Workbench clients reported `xwayland=false`, exact sizes of 1000×700 or 1256×756, and workspace 1. Instrumented runs have screenshots; controls have client and cursor snapshots but no screenshots because their purpose is whole-window prepaint comparison.

## Measurement boundaries

All reported times are GPUI debug-profiler CPU wall times. The callback metric is an aggregate interval over synchronous `Window::request_measured_layout` callbacks while an outermost root `Window::compute_layout` call is active.

- `root_compute_layout` is the sum of outermost `Window::compute_layout` intervals during root prepaint. It includes GPUI wrapper work, Taffy layout computation, and measure callbacks; nested compute-layout calls are included inside their outer interval once.
- `root_measure_callback_duration` is the union of time spent in measured-layout callbacks within those compute-layout intervals. The timer starts after `MeasureContext::handles()` and after downcasting the window core and frame state. It therefore includes the App context downcast, GPUI `Window` wrapper construction, and the user callback body. It does not include the initial handle extraction and window/frame-state downcasts. The count includes every callback invocation. If callbacks nest, the outermost callback interval is accumulated once while nested invocations are counted separately. No nested callbacks occurred in these captures.
- `root_compute_layout_outside_callbacks` is `root_compute_layout - root_measure_callback_duration`. It is a residual for layout-engine work and GPUI wrapper work outside the measured callback intervals. It is not pure Taffy-node time and does not allocate time to individual layout nodes or UI elements.
- `root_bounds_recursive_prepaint` is root `prepaint_as_root` time after subtracting compute-layout intervals. It includes root bounds resolution, descendant lazy pixel-snapped bounds, recursive element hooks, and rebuilt-view layout work outside those compute intervals; it is not pure element-hook time.
- `surrounding_prepaint_remainder` is the whole-window prepaint interval after subtracting the root call. It includes root stretching and surrounding work such as the inspector, deferred roots, prompts, drags, tooltips, and hit testing.

At source level, callback-union and outside-callback durations form a disjoint partition: each outside duration is computed with `compute_layout.checked_sub(callback_duration)`. Root bounds and surrounding remainder are likewise derived from the same draw snapshot. However, the raw 60 per-draw values are not serialized; logs preserve only aggregate summaries. A reader therefore cannot independently recompute the partition for every captured sample from the logs. The displayed-mean closure in the table is independently recomputable within 0.001 ms, the three-decimal display rounding, while per-sample closure is supported by source inspection. Counts and durations are reset at `layout_roots` start and snapshotted with the matching root prepaint sample. Each instrumented run retained 60 samples and dropped the remaining 6, 7, 3, and 3 root samples respectively; the callback buffer has the same 60-sample bound as the root attribution buffer.

## Instrumented results

Cells show **mean / p50** milliseconds over the same 60 samples. `Compute outside callbacks` is the residual defined above. Every run recorded 60 samples and zero unavailable samples. Callback invocation counts are total across those 60 samples; the per-frame count is shown in parentheses.

| Client | Run | Measure callbacks (nested) | Compute layout | Callback union | Compute outside callbacks | Bounds + recursive prepaint | Surrounding remainder | Whole prepaint, same 60-sample set |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| 1000×700 | A | 48,060 (0), 801/frame | 25.020 / 24.404 | 10.737 / 10.098 | 14.283 / 14.225 | 1.618 / 1.593 | 0.014 / 0.013 | 26.652 / 26.007 |
| 1000×700 | B | 48,060 (0), 801/frame | 24.567 / 23.930 | 10.404 / 9.789 | 14.163 / 14.142 | 1.579 / 1.557 | 0.014 / 0.013 | 26.160 / 25.534 |
| 1256×756 | A | 49,800 (0), 830/frame | 25.336 / 24.672 | 11.025 / 10.371 | 14.310 / 14.259 | 1.672 / 1.644 | 0.015 / 0.015 | 27.023 / 26.351 |
| 1256×756 | B | 49,800 (0), 830/frame | 25.581 / 24.868 | 11.099 / 10.406 | 14.482 / 14.463 | 1.676 / 1.647 | 0.016 / 0.015 | 27.272 / 26.568 |

Across the two runs per size, mean compute-layout time was 24.794 ms at 1000×700 and 25.459 ms at 1256×756. Callback-union means were 10.571 ms and 11.062 ms respectively, about 42.6% and 43.4% of the measured compute-layout interval. The remaining compute-layout residual averaged 14.223 ms and 14.396 ms. These are aggregate callback costs for the fixed scene; they do not identify expensive individual callbacks, elements, or nodes.

The full log also records p95 and maximum. Callback p95s were 10.084–10.740 ms, while maxima were 44.436–50.873 ms, showing occasional slow samples. Whole-prepaint maxima across the retained sets were 61–68 ms. The fixed three-second captures are too short to characterize those tails as stable performance percentiles.

## Instrumentation-off controls

Controls used the same debug binary, profiler feature, fixed scene, monitor, client size, and redraw workload, with `ELECTROCAD_GPUI_PREPAINT_DIAGNOSTICS` unset. The callback timer was gated off and attribution samples were unavailable by design. The table compares the existing all-event whole-window prepaint phase; instrumented and control captures are separate runs, not paired per-frame observations.

| Client | Run | Mode | Whole-prepaint draws | Mean / p50 / p95 / max (ms) |
|---|---|---|---:|---:|
| 1000×700 | A | Instrumented | 66 | 26.577 / 25.973 / 26.951 / 62.464 |
| 1000×700 | B | Instrumented | 67 | 26.102 / 25.537 / 25.987 / 61.137 |
| 1000×700 | control A | Attribution gate off | 66 | 26.512 / 25.976 / 26.442 / 59.565 |
| 1000×700 | control B | Attribution gate off | 67 | 26.125 / 25.457 / 26.961 / 60.882 |
| 1256×756 | A | Instrumented | 63 | 26.979 / 26.334 / 26.983 / 67.102 |
| 1256×756 | B | Instrumented | 63 | 27.226 / 26.554 / 27.154 / 67.912 |
| 1256×756 | control A | Attribution gate off | 63 | 27.069 / 26.342 / 26.735 / 69.206 |
| 1256×756 | control B | Attribution gate off | 57 | 30.082 / 27.402 / 45.155 / 82.052 |

At 1000×700, the two instrumented all-event means average 26.340 ms and the controls average 26.319 ms; their mean p50s are 25.755 ms and 25.717 ms. At 1256×756, instrumented means average 27.103 ms and controls 28.576 ms; mean p50s are 26.444 ms and 26.872 ms. The 1256×756 control B is noisy: it recorded 57 draws rather than 63, with a 30.082 ms mean, 45.155 ms p95, and 82.052 ms maximum. The comparisons change direction by size and run. They bound observed run-to-run variation but do not support a causal estimate of instrumentation overhead.

The controls disable active callback timestamps and root attribution while leaving the profiler-enabled binary and the opt-in gate check in place. Results are debug instrumented CPU times, not GPU execution or compositor-presentation measurements.

## Build and test validation

All validation ran from the detached worktree with build products in `/tmp/electrocad-gpui-measure-callback-target`. Exact commands and captured output are in `validation-commands.txt` and `validation.log`.

- Formatting for the Workbench and modified pinned GPUI files passed.
- `git diff --check` passed.
- Default and `frame-pacing-profiler` debug checks passed.
- Profiler-feature tests passed: **353 passed, 0 failed**.
- Profiler-feature release check passed.
- Profiler-feature debug build passed.
- Clippy on `electrocad-workbench-prototype` passed.

The pinned GPUI authoring crate emitted its existing unused `scheduler::RunnableMeta` warning; the release check also emitted its existing unused `rems` import warning. The instrumentation and Workbench hook introduced no additional warnings.

## Desktop restoration and evidence

After capture, the original `hyprland.lua` was restored byte-for-byte and reloaded. HDMI-A-1 returned to 3840×2160@30 at scale 1; workspace 1 contains only the original Ghostty client; cursor position is again (493, 491). Before/after monitor, client, workspace, and cursor snapshots compare equal. The original config SHA-256 is `03328c834226cb329247a64d69f87656842162c9dfc17ef3136a845e77ae7fad`; the before and after desktop screenshots have identical pixels (3840×2160; image difference bounding box is empty). The config was restored without a parser error.

Evidence files include:

- `run-1000-a/b.log`, `run-1256-a/b.log`: final instrumented summaries.
- `run-1000-control[-b].log`, `run-1256-control[-b].log`: attribution-gate-off controls.
- `run-*.png`: instrumented client-size screenshots; controls have client/cursor snapshots only.
- `run-*-clients.json`, `run-*-cursor.txt`: native Wayland client geometry and cursor position for each run.
- `desktop-before.png`, `desktop-after.png`; `monitor-*`, `clients-*`, `workspace-*`, `cursor-*`: desktop setup and restoration snapshots.
- `hyprland.lua-before`, `hyprland.lua-capture`, config hashes, and `hyprland-version.txt`: config and compositor state.
- `temporary-source.patch`, `patch-verification.txt`: exact patch and clean-application verification.
- `validation-commands.txt`, `validation.log`, `workbench-binary.sha256`: build and test evidence.
- `SHA256SUMS.txt`: checksums for the report and evidence files.

No product layout optimization or dependency decision was changed in this experiment.

## Proposed next backlog item

Keep P1 #4 open. Add opt-in, bounded callback-family buckets (starting with
text, list, and uniform-list measurement call sites) to identify which class of
callback accounts for the measured aggregate before attempting a layout
optimization. Repeat the same native Wayland captures with profiler-on controls
and source-enforced closure checks; preserve bounded per-sample rows if
independent numerical recomputation is required. Make one change only if a
specific contributor is demonstrated; then compare correctness, callback cost,
total prepaint, and run-to-run variability. The current aggregate does not
justify attributing the cost to text, Taffy nodes, or any single element.
