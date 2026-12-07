# GPUI root prepaint attribution: temporary Wayland measurement

**Date:** 2026-12-07
**Status:** Four final-label instrumented captures and four instrumentation-off controls completed. The temporary worktree is retained for independent source review.

## Scope and setup

This diagnostic used a disposable detached worktree at
`/tmp/electrocad-gpui-prepaint-worktree`, based on pushed commit
`fe55a2a2489c18c1b445d635a9119f8ec3b0e9a9` (`Measure fixed-scene viewport CPU
cost`). It copied pinned `bite-gp-authoring 1.25.203` source from
`/home/nick/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/bite-gp-authoring-1.25.203`
into `target/gpui-prepaint-temp/bite-gp-authoring-1.25.203` and added a local
`[patch.crates-io]` entry only in that worktree. The main checkout's manifest,
lockfile, and product source were not changed by this experiment. The exact
change set is preserved in [temporary-source.patch](temporary-source.patch);
the worktree remains available for review.

The build used Rust 1.97.1 and a separate target directory,
`/tmp/electrocad-gpui-prepaint-target`. The extra GPUI timers are compiled with
the `profiler` feature, and the opt-in environment parser returns false in
non-debug builds. The debug-only flag is
`ELECTROCAD_GPUI_PREPAINT_DIAGNOSTICS=1`. It adds no per-frame I/O and stores at
most 60 root-prepaint samples. The fixed-scene Workbench recorder emits one
bounded summary after its three-second redraw workload.

The desktop was Hyprland 0.57.2 on native Wayland (`WAYLAND_DISPLAY=wayland-1`,
scale 1), with HDMI-A-1 temporarily at 1920×1080@60. Each client-size capture
used two instrumented launches at 1000×700 and two at 1256×756. Four additional
control launches at each size used the same final debug build and workload with
`ELECTROCAD_GPUI_PREPAINT_DIAGNOSTICS` unset. No pointer events occurred during
any measured capture. The same Battery scene remained selected and simulation
state remained Ready.

## Measurement boundaries

The reported categories are CPU wall time in GPUI's debug profiler.

- **`root_compute_layout`** is the sum of outermost `Window::compute_layout`
  CPU intervals during the main root's `prepaint_as_root` call. It includes the
  GPUI method wrapper, Taffy layout computation, and measure callbacks; nested
  `Window::compute_layout` calls are included in the outer interval rather than
  counted twice. This is not per-node Taffy timing.
- **`root_bounds_recursive_prepaint`** is the measured `prepaint_as_root`
  duration after subtracting those outermost compute-layout intervals. It
  includes root bounds resolution, descendant lazy pixel-snapped bounds,
  recursive element hooks, and any rebuilt-view layout work outside the
  measured compute intervals. It is not pure element-hook time.
- **`surrounding_prepaint_remainder`** is the existing whole-window prepaint
  duration after subtracting the complete root call. It includes root
  stretching, inspector and deferred-root work, prompts, drags, tooltips, and
  hit testing. The three categories are
  disjoint by construction and close to the existing whole-prepaint duration
  on the same samples.

The existing phase summary retains all 64–67 draw events. The extra categories
store the first 60 valid samples and report the remaining 4–7 as dropped; none
were unavailable in the instrumented runs. Across all four instrumented runs,
the displayed component means close to the matching 60-sample whole-prepaint
mean within 0.001 ms. The all-draw prepaint mean can differ because it uses
more than 60 events.

## Results

All values are milliseconds. Component columns are mean / p50 / p95 / maximum
for the same bounded 60-frame sample. `Whole prepaint, same sample` is the
matched value used to check the decomposition. `Whole phase mean` retains the
existing full event count.

| Client | Run | `Window::compute_layout` CPU | Bounds + recursive prepaint | Surrounding remainder | Whole prepaint, same sample | Whole phase mean (`n`) |
|---|---|---:|---:|---:|---:|---:|
| 1000×700 | A | 24.603 / 24.021 / 24.452 / 58.627 | 1.569 / 1.551 / 1.684 / 1.708 | 0.014 / 0.014 / 0.016 / 0.019 | 26.186 / 25.618 / 26.104 / 60.324 | 26.116 (`67`) |
| 1000×700 | B | 24.055 / 23.433 / 23.934 / 57.449 | 1.516 / 1.501 / 1.575 / 1.742 | 0.014 / 0.014 / 0.015 / 0.019 | 25.585 / 24.958 / 25.464 / 59.205 | 25.521 (`67`) |
| 1256×756 | A | 24.605 / 23.831 / 24.265 / 66.665 | 1.601 / 1.588 / 1.673 / 1.865 | 0.015 / 0.015 / 0.016 / 0.017 | 26.221 / 25.417 / 25.876 / 68.546 | 26.172 (`64`) |
| 1256×756 | B | 24.577 / 23.646 / 25.437 / 62.731 | 1.595 / 1.564 / 1.713 / 1.992 | 0.015 / 0.015 / 0.017 / 0.018 | 26.188 / 25.253 / 27.171 / 64.431 | 26.164 (`64`) |

Across the two instrumented runs per size, mean `Window::compute_layout` CPU
time is **24.329 ms** at 1000×700 and **24.591 ms** at 1256×756. It accounts
for about **94%** of the matched whole-prepaint means (25.886 ms and 26.205 ms).
Bounds plus recursive prepaint averages 1.543 ms and 1.598 ms; the surrounding
remainder averages 0.014 ms and 0.015 ms. The dominant measured CPU cost is
therefore in the root `Window::compute_layout` call, not in the remaining root
prepaint traversal.

### Instrumentation-off controls and observed timer overhead

The control launches used the same final temporary application, fixed scene,
monitor, window sizes, and GPUI frame profiler, with only
`ELECTROCAD_GPUI_PREPAINT_DIAGNOSTICS` unset. Each has zero timed attribution
samples (`samples=0`; all draw events are marked unavailable), so the renamed
category fields are emitted only as `n=0` / `n/a`. Their existing whole-window
prepaint phase means were:

| Client | Control A | Control B | Mean of controls |
|---|---:|---:|---:|
| 1000×700 | 25.671 ms (`n=68`) | 25.422 ms (`n=68`) | 25.547 ms |
| 1256×756 | 26.296 ms (`n=65`) | 26.923 ms (`n=63`) | 26.610 ms |

The instrumented runs' existing all-event prepaint means average 25.819 ms at
1000×700 and 26.168 ms at 1256×756. Compared with these controls, the observed
mean difference is +0.272 ms (+1.1%) at 1000×700 and −0.442 ms (−1.7%) at
1256×756. The difference changes sign with client size; these are separate
short captures, not paired per-frame A/B estimates. They do not support a
stable causal estimate of timer overhead. The prior uninstrumented phase study
reported 26.166 ms and 26.529 ms at these sizes, also context rather than a
paired control. All attribution values are instrumented debug timings only.

This measurement does not include GPU execution or compositor presentation.

## Build and test validation

All commands ran in the detached temporary worktree. `CARGO_TARGET_DIR` kept
build products separate from the project target directory.

```text
cargo +1.97.1 fmt --manifest-path prototypes/workbench-ui/Cargo.toml
rustup run 1.97.1 rustfmt --edition 2024 target/gpui-prepaint-temp/bite-gp-authoring-1.25.203/src/window.rs target/gpui-prepaint-temp/bite-gp-authoring-1.25.203/src/profiler.rs
git diff --check
CARGO_TARGET_DIR=/tmp/electrocad-gpui-prepaint-target cargo +1.97.1 check --manifest-path prototypes/workbench-ui/Cargo.toml
CARGO_TARGET_DIR=/tmp/electrocad-gpui-prepaint-target cargo +1.97.1 check --manifest-path prototypes/workbench-ui/Cargo.toml --features frame-pacing-profiler
CARGO_TARGET_DIR=/tmp/electrocad-gpui-prepaint-target cargo +1.97.1 test --manifest-path prototypes/workbench-ui/Cargo.toml --features frame-pacing-profiler
CARGO_TARGET_DIR=/tmp/electrocad-gpui-prepaint-target cargo +1.97.1 check --release --manifest-path prototypes/workbench-ui/Cargo.toml --features frame-pacing-profiler
CARGO_TARGET_DIR=/tmp/electrocad-gpui-prepaint-target cargo +1.97.1 build --manifest-path prototypes/workbench-ui/Cargo.toml --features frame-pacing-profiler
CARGO_TARGET_DIR=/tmp/electrocad-gpui-prepaint-target cargo +1.97.1 clippy --manifest-path prototypes/workbench-ui/Cargo.toml --features frame-pacing-profiler --bin electrocad-workbench-prototype
```

Formatting, `git diff --check`, both checks, release check, debug build, and
Clippy on the Workbench binary passed. The profiler-feature suite passed
**352 tests, 0 failed**. Clippy reported one existing pinned-GPUI warning for
unused `scheduler::RunnableMeta`; its release build also emitted an unused
`rems` import warning. No warnings were reported for the Workbench hook.

## Follow-up

The result narrows the next optimization question to what dominates the root
`Window::compute_layout` call, especially measure callbacks versus the
remaining Taffy root computation. This instrumentation cannot allocate layout
time to individual nodes or elements. A follow-up should use a controlled
diagnostic patch or layout-engine callbacks to separate those contributors,
then make one evidence-driven change and repeat the same captures. No layout
optimization was made in this task.

## Restoration and evidence files

The final snapshots match the starting desktop exactly: HDMI-A-1 at
3840×2160@30, scale 1; workspace 1; the original Ghostty client only; cursor
(493, 491); and unchanged `hyprland.lua` SHA-256
`03328c834226cb329247a64d69f87656842162c9dfc17ef3136a845e77ae7fad`. The
temporary monitor mode and window rule were removed by restoring the original
config and reloading it.

- `run-1000-a.log`, `run-1000-b.log`, `run-1256-a.log`, `run-1256-b.log`: final-label instrumented runs.
- `run-1000-control.log`, `run-1000-control-b.log`, `run-1256-control.log`, `run-1256-control-b.log`: refreshed instrumentation-off controls.
- `run-*-clients.json`: exact native Wayland client lists and sizes. Controls have no screenshots because they are used only for whole-phase timing comparison.
- `run-*.png`: instrumented client-size screenshots; `desktop-before.png` and `desktop-after.png`: desktop restoration evidence.
- `monitor-before.json`, `monitor-capture-start.json`, `monitor-after.json`, `clients-before.json`, `clients-after.json`, `workspace-*.json`, `cursor-*.txt`: Wayland setup and restoration evidence.
- `hyprland-lua-before.sha256`, `hyprland-lua-after.sha256`: config integrity evidence.
- `temporary-source.patch`: exact temporary source, application, and manifest changes.
- `SHA256SUMS.txt`: checksum manifest for the report and evidence files.
