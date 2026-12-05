# Draw-once recovery banner timing repeat

**Date:** 2026-12-05
**Reviewer:** fresh independent native Wayland UX critic
**Scope:** Repeat the 1256×756 held `draw-once` case and sample the viewport error banner immediately after the first successful draw is logged.

## Environment and preservation

Hyprland 0.57.2, native Wayland (`xwayland=false`), `WAYLAND_DISPLAY=wayland-1`, HDMI-A-1 at 3840×2160 logical pixels and scale 1. The workbench debug binary SHA-256 is in [`environment.txt`](environment.txt). The test client was verified at 1256×756 at logical origin `(100,100)`.

The session began with only the existing Ghostty client on workspace 1. After the test, the workbench process was terminated, the cursor was returned to the prior recorded logical position `(158,0)`, and the same client/workspace state was captured. The project was not edited or saved and no simulation was run.

## Result

The banner was visible in the first screenshot associated with successful-draw recovery. The next screenshot showed the recovered scene without the banner. The timing log records recovery at 16:16:49.595 local time; the first `grim` capture took 115 ms and completed at 16:16:49.710. The following capture took 123 ms and completed at 16:16:49.833. Since screenshots are acquired during each `grim` call and its internal presentation timestamp is not exposed, these are capture windows rather than exact pixel presentation times.

The banner was absent in every later sample through the 2 s settled capture. Thus the prior round49 observation repeats as a brief stale overlay around the first post-recovery frame, but this run found it gone by the following capture window (roughly 0.12–0.24 s after the recovery log). It does not look like a persistent recovery defect and does not warrant a separate backlog item. The first-frame transition can remain documented under P1 #4 as a short overlay synchronization delay.

| Sample | Capture window relative to recovery log | Observation |
|---|---:|---|
| `recovered-0ms.png` | 0–115 ms | Circuit rendered; old error banner still visible |
| `recovered-100ms.png` | 115–238 ms | Circuit rendered; banner absent |
| `recovered-250ms.png` | 238–323 ms | Banner absent |
| `recovered-500ms.png` | 323–592 ms | Banner absent |
| `recovered-1000ms.png` | 592–1116 ms | Banner absent |
| `recovered-settled-2000ms.png` | 1116–2107 ms | Banner absent |

The injected failure was held for 10 s. A Hyprland-injected click inside the banner did not end the hold. The recovery log followed at T+10.609 s and the complete circuit scene returned.

## Evidence

- [Held banner](held.png) · [held after synthetic click](held-after-click.png)
- [first post-recovery capture](recovered-0ms.png) · [next capture](recovered-100ms.png) · [250 ms target](recovered-250ms.png) · [500 ms target](recovered-500ms.png) · [1 s target](recovered-1000ms.png) · [2 s settled](recovered-settled-2000ms.png)
- [Timestamped compositor/application log](input-log.txt) · [application log](app.log)
- [Environment and binary digest](environment.txt) · [client geometry](client-during.json) · [desktop snapshots before](clients-before.json) and [after](clients-after.json) · [workspace before](active-workspace-before.json) and [after](active-workspace-after.json)
- [SHA-256 manifest](sha256-manifest.txt)

## Limits

Pointer input was injected through Hyprland, not physical hardware. Screenshot acquisition took 73–123 ms and does not expose the compositor frame timestamp, so this does not measure the exact duration of the stale banner. It tests an application-level one-shot draw fault, not GPU device loss, fractional scale, other window sizes, or simultaneous simulation. The diagnostic still reports the first render at 894×577 px even though the client was resized to the verified 1256×756 target before capture.
