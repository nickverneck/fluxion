# Independent 60 Hz Wayland frame-pacing critique

## Result

The Workbench rendered and accepted orbit gestures at both 1000×700 and
1256×756 in a native Wayland session at 1920×1080@60, scale 1. No visible
layout, resize, or selection issue was found in this bounded pass. I reproduced
one 60-draw diagnostic batch at each client size in the same Workbench process.
The first report's claim that the hook is one-shot per process is incorrect;
the hook is re-armed for each pointer interaction.

## Independent diagnostic batches

Built revision `fa23758c7f11e62661f6ec172fd6833be3836a1b` with Rust 1.97.1 and
launched `ELECTROCAD_FRAME_DIAGNOSTICS=1` on Hyprland 0.57.2. Hyprland client
metadata reported `xwayland=false` for the Workbench. The host output reported
1920×1080@60.000 Hz; the host GPU is an RTX 3080, but the diagnostic hook does
not expose selected wgpu adapter/backend identity.

At each size, the same script made a 280 px horizontal canvas orbit using 160
injected pointer steps with a requested 30 ms delay. Actual gesture durations
were 6.134 s at 1000×700 and 6.094 s at 1256×756, including compositor-command
overhead. Each independent batch contained 60 `Viewport::draw` calls and 59
draw-entry intervals:

| Client | Draw-entry min / mean / p50 / p95 / max (ms) | CPU prepare+encode mean (ms) | CPU submit-call mean (ms) | CPU `paint_texture` mean (ms) | CPU full draw mean (ms) |
|---|---:|---:|---:|---:|---:|
| 1000×700 | 42.339 / 46.049 / 44.214 / 56.390 / 57.615 | 0.552 | 0.105 | 0.013 | 0.674 |
| 1256×756 | 43.896 / 48.526 / 46.367 / 59.138 / 60.216 | 0.515 | 0.109 | 0.017 | 0.644 |

The 1000×700 batch is close to the original report's 45.484 ms mean / 43.627
ms median. This independently confirms the reported order of magnitude. The
1256×756 batch was also obtained in the same process after resizing and a
second gesture. Its scene visibly rotated and remained rendered. At both
sizes, Battery stayed selected, the default project remained unsaved, and no
simulation ran.

## Hook discrepancy and timing limits

The original report states: “The diagnostic hook is one-shot per process.”
This is not how the current code behaves. `FrameDiagnostics::begin_interaction`
clears its samples and sets collection active; `end_interaction` clears and
stops collection. `Viewport::begin_frame_diagnostics_interaction` and
`end_frame_diagnostics_interaction` expose that reset path in
[`viewport.rs`](../../../../prototypes/workbench-ui/src/viewport.rs#L922) and
[`viewport.rs`](../../../../prototypes/workbench-ui/src/viewport.rs#L1118).
The 60-sample batch itself turns collection off, but a subsequent pointer
interaction starts another batch. The successful second batch in this review
confirms this behavior. The original failed second attempt at 1256×756 began at
local x=230, outside the viewport canvas in that layout; a new process was not
required once the start coordinate moved inside the canvas.

These diagnostics measure draw-entry intervals during injected pointer motion,
not compositor presentation intervals, displayed FPS, or GPU execution. The
injected gesture itself took about 6.1 seconds for 160 requested 30 ms steps,
so input delivery/command overhead is a material cadence limit in this test.
CPU draw phases averaged below 0.7 ms, but that does not establish GPU or
presentation cost. Do not attribute the 44–49 ms medians to renderer throughput
from this capture alone.

**Recommended P1 #4 follow-up:** add an independent presentation/GPU timing
path or a controlled animation/load that does not depend on synthetic pointer
event cadence, then recheck idle and active viewport behavior at 60 Hz. Keep
the current diagnostics labeled as draw-entry/CPU-call measurements. This is a
renderer validation gap; this review does not establish a code-level frame-rate
regression.

## Restoration and evidence

The Workbench was closed without saving. HDMI-A-1 was restored to
3840×2160@30, scale 1, position 0×0. Monitor, client, workspace, and cursor
snapshots compare byte-for-byte with the before state. Only the original
Ghostty window remains at (22,22), 3796×2116, workspace 1; cursor position is
1810,23.

- Diagnostics: [1000×700](diagnostic-1000x700.txt),
  [1256×756](diagnostic-1256x756.txt)
- Screenshots: [idle](idle-settled-1000.png),
  [1000×700 orbit](after-orbit-1000.png), [1256×756 orbit](after-orbit-1256.png)
- Input: [driver](driver.py), [event trace](input-log.jsonl)
- Restoration: [monitor before](monitors-before.json),
  [monitor after](monitors-after.json), [client before](clients-before.json),
  [client after](clients-after.json), [workspace before](workspaces-before.json),
  [workspace after](workspaces-after.json), [cursor before](cursor-before.txt),
  [cursor after](cursor-after.txt)

This review uses synthetic Hyprland input. It does not test physical pointer
devices, compositor presentation timestamps, GPU timestamp queries, a lower
capability adapter, Orca speech, or release licensing.
