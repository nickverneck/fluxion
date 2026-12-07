# Opt-in viewport GPU timestamp experiment

This is a bounded diagnostic prototype for the central wgpu viewport. It does not measure the whole GPUI frame or compositor presentation, and it does not complete P1 #4 beyond this subtask. No production dependency or default behavior was changed.

## Capture and device

The run used the isolated worktree `codex/gpu-timestamp-query` at base commit `26f86f587c3d79e069404062bcf99f3d81c523ce`. The debug workbench binary was `4d4f67f432e77fe7f32cb19238d3491b22b06ff6d8bc87947eccf5a71b509f4b` (SHA-256). The same binary was used for control and instrumented runs; only `ELECTROCAD_GPU_TIMESTAMP_QUERIES=1` differed. The debug diagnostic requires explicit opt-in, requests both `TIMESTAMP_QUERY` and `TIMESTAMP_QUERY_INSIDE_ENCODERS` only if supported, and reports unavailable explicitly. The GPUI device creation patch retries without those optional features if normal device creation rejects them.

The shared device reported NVIDIA GeForce RTX 3080, Vulkan, discrete GPU, vendor `0x10de`, device `0x2206`, driver `NVIDIA 620.85.02`; both required timestamp features were available. Wgpu reported `timestamp_period_ns=1.0`, so the observed tick deltas convert at 1 ns/tick on this adapter/backend/driver.

Captures were made in Hyprland 0.57.2 on native Wayland, with exact logical client sizes 1000×700 and 1256×756, on a 3840×2160 monitor at scale 1. Four control and four instrumented measured runs were recorded per size, with one warmup per condition/size and balanced run ordering. Each capture used the existing fixed-scene redraw/frame-pacing harness for about three seconds. The runner is `capture.py`; to reproduce in the same configured environment, set `ELECTROCAD_GPU_TIMESTAMP_EVIDENCE` to a writable output directory and run `python3 capture.py` from a Wayland session with `WAYLAND_DISPLAY`, `hyprctl`, and `grim` available. The script unsets `DISPLAY`, verifies the app client is not Xwayland, captures before/after desktop state, removes its temporary Hyprland rule, and restores the previous workspace/window.

Raw logs, per-run JSON metadata and client records, screenshots, and before/after desktop snapshots are retained beside this report. Run `python3 audit.py` in this directory to verify the recorded pairing, binary hash, Wayland sizing, adapter metadata, tick ordering/conversion, reported error counters, screenshots, and restoration snapshots. `audit-results.json` is the machine-readable output.

## Results

All 16 measured windows were native Wayland and exited cleanly. The eight controls emitted no timestamp samples. Timestamp queries were available in all eight instrumented runs. At 1000×700, all four runs produced 60 valid samples each. At 1256×756, two runs produced 60 valid samples and two produced 59 by the fixed three-second report boundary; those are correctly labeled `partial` with one result still pending, not treated as full batches. Across the instrumented runs, 478 ordered sample pairs were valid. Every `end_ticks` exceeded `start_ticks`, every reported delta equaled their difference, and durations matched delta × 1 ns/tick. No equal/reversed pairs, unusable pairs, map errors, poll errors, or map-in-flight skips were observed.

Observed delta quantization was backend-specific and coarse at these durations. At 1000×700, the four runs produced 8,192 ticks (11 samples), 9,216 (217), and 10,240 (12). At 1256×756, they produced 9,216 ticks (30), 10,240 (201), and 11,264 (7). The corresponding per-size medians were 9,216 ns and 10,240 ns. Across all captures the median was 10,240 ns, with a range of 8,192–11,264 ns. These are measurements from this specific RTX 3080/Vulkan/driver setup, not a portable precision guarantee.

`map_result_observed_latency_us` measures elapsed wall time from queue submit until a later viewport draw observes the asynchronous map callback after nonblocking device polling. It includes redraw/poll cadence, not only GPU-to-CPU transfer time. Across 478 observations it ranged from 42.409 to 76.692 ms, with a 45.825 ms median and 66.499 ms 95th percentile by nearest rank. No map operation used a blocking `Wait` poll.

CPU timings are wall-clock portions of `Viewport::draw`, not GPU execution time. Median per-run `cpu_viewport_draw_total` means were 0.6575 ms control and 0.6880 ms instrumented at 1000×700, and 0.6555 ms control and 0.6895 ms instrumented at 1256×756. These small four-run comparisons are descriptive only; they are not a causal estimate or whole-application overhead benchmark. The `cpu_prepare_encode` segment was higher with timestamps (0.518 to 0.620 ms at 1000×700; 0.512 to 0.618 ms at 1256×756), while queue-submit call time moved in the opposite direction. Treat the total difference cautiously because submission can include driver scheduling effects. GPUI frame-pacing reports correctly state `compositor_presentation_timestamp=unavailable gpu_execution_time=unmeasured`.

Control and instrumented screenshots were byte-identical at each size. Before/after snapshots for active window/workspace, clients, monitors, workspaces, cursor, and the Hyprland configuration hash were byte-identical. The transient window rule was removed and the baseline Ghostty window/workspace restored.

## Implementation and checks

`gpui-timestamp-query.patch` is the exact temporary patch against the pinned `bite-gp-wgpu 1.25.203` registry source. `workbench-timestamp-probe.patch` contains only the prototype app source changes. The workbench used this temporary Cargo override while building:

```toml
[patch.crates-io]
bite-gp-wgpu = { path = "/dev/shm/electrocad-bite-gp-wgpu-timestamp" }
```

That override and its path-sourced lockfile edit are experimental only and are excluded from `workbench-timestamp-probe.patch`. The app remains on its existing registry dependency graph outside this diagnostic worktree.

Checks run against the prototype workbench, with the shared target directory reused:

```text
cargo fmt -- --check
CARGO_TARGET_DIR=/home/nick/dev/fluxion/target cargo test --features frame-pacing-profiler
  358 passed, 0 failed
CARGO_TARGET_DIR=/home/nick/dev/fluxion/target cargo clippy --all-targets --features frame-pacing-profiler -- -D warnings
  passed
CARGO_TARGET_DIR=/home/nick/dev/fluxion/target cargo build --features frame-pacing-profiler
  passed
```

The focused GPUI feature-gate test imports the exact `timestamp_features.rs` file from `feature-gate-harness/` and passes (1 test):

```text
CARGO_TARGET_DIR=/home/nick/dev/fluxion/target cargo test --offline --manifest-path docs/ux-evidence/gpu-timestamp-wayland/feature-gate-harness/Cargo.toml
  1 passed, 0 failed
```

That standalone harness emits `dead_code` warnings because it includes the dependency module only to run its unit test; those items are used by GPUI in the patched crate. Workbench tests also cover opt-in feature checks, both missing-feature combinations, equal and reversed ticks, invalid period, period conversion, and finite duration.

## Feasibility and limits

The experiment works without a permanent fork by applying a temporary Cargo path patch and using GPUI's shared device and queue. The pinned GPUI API currently creates and owns that device internally and offers no application hook to request optional timestamp features. Therefore a maintainable upstream integration needs a GPUI API change; without it, a lasting application integration would need a maintained fork/patch or a separately owned renderer/device with a different interop architecture. The temporary patch demonstrates feasibility of the viewport measurement itself, not a permanent no-fork integration path.

This prototype captures only the command stream submitted for the viewport render pass, plus its query resolve/copy operations. It does not measure GPUI panels, GPU queue wait or all device work, compositor presentation, display scanout, or whole-app CPU/GPU usage. `map_result_observed_latency_us` must not be described as DMA duration. Only one sample can be in flight, readback is asynchronous, and all pending/skip/error outcomes are reported. This experiment should not be used to claim 60 FPS or application-level GPU performance.

## Files

- `gpui-timestamp-query.patch` — temporary patch to the pinned GPUI wgpu crate.
- `workbench-timestamp-probe.patch` — temporary viewport instrumentation and report hook.
- `audit.py`, `audit-results.json` — evidence validation script and results.
- `run-*.log`, `run-*.meta.json`, `run-*-client.json` — measured raw runs.
- `warmup-*` — warmup runs.
- `screen-*.png` — control/instrumented viewport captures.
- `before-*`, `after-*` — desktop restoration snapshots.
- `SHA256SUMS`, `manifest.json` — evidence and source hash records.
