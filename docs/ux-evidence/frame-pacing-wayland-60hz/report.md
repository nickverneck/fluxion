# Native Wayland frame diagnostics at 60 Hz

**Date:** 2026-12-06 08:30–08:34 EST

**Revision:** `fa23758c7f11e62661f6ec172fd6833be3836a1b`

## Environment

- Hyprland 0.57.2, native Wayland (`WAYLAND_DISPLAY=wayland-1`), HDMI-A-1 at **1920×1080 @ 60.000 Hz**, scale 1, position 0×0. The live monitor query confirmed the active mode.
- Host GPU: NVIDIA GeForce RTX 3080, driver 620.85.02. The existing diagnostic hook does not expose the selected wgpu adapter/backend, so this records host hardware and does not claim that the adapter identity was measured. `vulkaninfo` was unavailable.
- Debug Workbench built from the revision above with Rust 1.97.1 and run with `ELECTROCAD_FRAME_DIAGNOSTICS=1`. Hyprland reported `xwayland=false` for both processes.
- The client was placed at `(100,100)`, with logical bounds **1000×700** and **1256×756**. At each size an idle-view screenshot was captured before the gesture. The hook is gesture-scoped and exposes no idle draw count or idle interval statistics; the screenshots are visual idle evidence only.

## Method

At each size, the Workbench opened its default Battery example. No project data was edited or saved, and no simulation was run. A synthetic Hyprland pointer performed a left-button blank-canvas orbit drag using the same 280 px horizontal travel, 160 motion steps, and 30 ms requested delay per step. The actual bounded gesture durations, including per-step compositor command overhead, were 6.050 s at 1000×700 and 6.125 s at 1256×756. Each successful batch contains 60 `Viewport::draw` calls and 59 intervals between draw-entry timestamps.

The diagnostic hook starts a new batch for each pointer interaction. At 1256×756, the first attempted gesture used local x=230, which fell outside the viewport canvas in the wider layout, so it produced no complete batch. The corrected gesture started at local x=300 and produced the reported wide-layout batch; that capture used a fresh process, though the hook does not require a process restart between gestures. The successful gesture start/end coordinates and all injected events are retained in `input-log.jsonl`.

## Results

All interval and CPU values are milliseconds. Interval statistics use 59 successive draw-entry intervals; phase statistics use 60 draws.

| Client | Draw-entry interval min / mean / p50 / p95 / max | CPU prepare + encode mean | CPU queue-submit call mean | CPU `paint_texture` call mean | CPU full `Viewport::draw` mean |
|---|---:|---:|---:|---:|---:|
| 1000×700 | 41.062 / 45.484 / 43.627 / 57.157 / 61.514 | 0.534 | 0.104 | 0.013 | 0.653 |
| 1256×756 | 44.728 / 48.795 / 47.372 / 58.319 / 59.101 | 0.541 | 0.104 | 0.017 | 0.665 |

Full CPU phase distributions (min / mean / p50 / p95 / max):

| Client | Prepare + encode | Queue-submit call | `paint_texture` call | Full `Viewport::draw` |
|---|---:|---:|---:|---:|
| 1000×700 | 0.491 / 0.534 / 0.511 / 0.733 / 0.739 | 0.076 / 0.104 / 0.103 / 0.112 / 0.114 | 0.013 / 0.013 / 0.013 / 0.013 / 0.013 | 0.613 / 0.653 / 0.631 / 0.854 / 0.863 |
| 1256×756 | 0.503 / 0.541 / 0.514 / 0.732 / 0.788 | 0.082 / 0.104 / 0.103 / 0.112 / 0.117 | 0.016 / 0.017 / 0.017 / 0.017 / 0.024 | 0.604 / 0.665 / 0.637 / 0.861 / 0.926 |

## Comparison with the 30 Hz capture

The prior [30 Hz native Wayland report](../frame-pacing-wayland-final/report.md) measured the same 1000×700 logical client size at 3840×2160 @ 30 Hz and reported 56.036 / 67.105 / 66.654 / 69.618 / 100.155 ms draw-entry intervals (min / mean / p50 / p95 / max). Its mean CPU phase times were 0.536 ms prepare + encode, 0.111 ms queue-submit call, 0.013 ms `paint_texture` call, and 0.663 ms full draw.

The 60 Hz run's 1000×700 draw-entry mean and median were lower than that observation; the 1256×756 run also completed its gesture batch. This is a descriptive comparison between two bounded captures, not a controlled causal result: monitor mode and capture context differed. Both measured medians (43.627 and 47.372 ms) are longer than the nominal 16.667 ms display period. They are **draw-entry intervals**, not compositor presentation intervals or FPS. The CPU phase durations are wall-clock time spent in named CPU-side calls, not GPU execution or presentation time. These data do not establish 60 presented frames per second or GPU throughput.

## Restoration and evidence

HDMI-A-1 was restored to **3840×2160 @ 30.000 Hz**, scale 1, position 0×0. The Workbench processes were closed. Before/after monitor, client, workspace, and cursor snapshots compare byte-for-byte: the only client is the original Ghostty window at `(22,22)`, size 3796×2116, on workspace 1; the cursor is `(1810,23)`. No project edit, save, or simulation occurred.

- Diagnostic output: [1000×700](diagnostic-1000x700.txt), [1256×756](diagnostic-1256x756.txt)
- Input trace: [synthetic gesture log](input-log.jsonl), [driver](driver.py)
- Views: [1000×700 idle](idle-1000x700.png), [1000×700 after orbit](after-orbit-1000x700.png), [1256×756 idle](idle-1256x756.png), [1256×756 after orbit](after-orbit-1256x756.png)
- Checksums: [1000×700 captures](sha256-1000x700.txt), [1256×756 captures](sha256-1256x756.txt), [debug binary](binary-sha256.txt)
- Session details: [active 60 Hz mode](monitors-60hz.txt), [restored mode](monitors-after.txt), [GPU host](gpu.txt), [Hyprland](hyprland-version.txt), [Rust](rust-version.txt), [revision](revision.txt)
- Restoration snapshots: [monitor before](monitors-before.json), [monitor after](monitors-after.json), [client before](clients-before.json), [client after](clients-after.json), [workspace before](workspaces-before.json), [workspace after](workspaces-after.json), [cursor before](cursor-before.txt), [cursor after](cursor-after.txt)

This capture adds draw-entry and CPU call measurements at one 60 Hz host mode and two client sizes. It does not close the broader P1 #4 release review: selected wgpu adapter/backend identity, compositor presentation timing, GPU execution timing, physical pointer input, and release/package approval remain outside this measurement.
