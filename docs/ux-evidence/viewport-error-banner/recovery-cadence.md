# Viewport recovery capture cadence follow-up

**Date:** 2026-12-04  
**Scope:** Recheck the early blank 1256×756 screenshot observed after the debug-only initialization fault cleared. The question was whether rendering remained blank for seconds or the earlier screenshot caught a short transition.

## Method

Two fresh debug workbench processes were launched on native Wayland with `ELECTROCAD_VIEWPORT_FAULT=init-once` and `ELECTROCAD_VIEWPORT_FAULT_HOLD_MS=10000`. Each window was floated and set to the exact requested dimensions at screen position `(100, 100)` before capture began. Once the injected failure appeared in the process log, a Python driver captured the whole window with `grim`, sleeping 200 ms between calls. Each `grim` call added about 90–110 ms, yielding an observed cadence of roughly 290–310 ms. Sampling continued through recovery and for more than two seconds after the monitor logged `recovered after a successful draw`.

The recovery log is emitted by the 100 ms Workbench monitor after the GPU callback has already returned a successful draw and cleared the error state. Therefore, a scene visible before that log confirms the first successful frame was produced before the monitor reported recovery.

## Results

| Window | Captures | Sample span | Recovery log | Last failure-visible sample | First scene-visible sample |
| --- | ---: | ---: | ---: | --- | --- |
| 1000×700 | 42 | 0.00–12.04 s | 10.062 s | 9.67 s | 9.96 s |
| 1256×756 | 41 | 0.00–12.09 s | 10.052 s | 9.64 s | 9.94 s |

At both sizes, the last sample before the transition still showed the error banner and the next sample showed the rendered scene with the banner gone. Every later sample showed the scene; no multi-second blank interval was observed. In each run, scene content was visible in a capture about 0.1 s before the monitor emitted its recovery log.

Representative adjacent captures:

- 1000×700: [failure visible at 9.67 s](recovery-cadence/1000x700-failure-visible-t9.67s.png), [scene visible at 9.96 s](recovery-cadence/1000x700-scene-visible-t9.96s.png).
- 1256×756: [failure visible at 9.64 s](recovery-cadence/1256x756-failure-visible-t9.64s.png), [scene visible at 9.94 s](recovery-cadence/1256x756-scene-visible-t9.94s.png).

The original five-second difference between two screenshots is most consistent with capture timing. This sampling cannot rule out a brief blank frame or a blank interval shorter than the approximately 300 ms capture cadence. No product code change is supported by this reproduction.

## Cleanup and limits

Only dedicated fault-injection processes on workspace 4 were resized or terminated. The original workbench process (PID 259162) remained untouched on workspace 3. Workspace 2 was restored as active; `toolkit-accessibility` remained `true`, `screen-reader-enabled` remained `false`, and the AT-SPI status was not changed during these runs.

This checks the application-level initialization fault on an RTX 3080, not real GPU device loss. Captures are discrete screenshots, not a continuous video or presentation-timing measurement.
