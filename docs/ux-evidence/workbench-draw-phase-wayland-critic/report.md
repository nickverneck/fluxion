# GPUI draw-phase diagnostic: native Wayland critic

**Date:** 2026-12-07
**Compositor:** Hyprland 0.57.2, native Wayland (`xwayland=false`)
**Display during captures:** HDMI-A-1, 1920×1080 at 60.000 Hz, scale 1
**GPU:** NVIDIA RTX 3080
**Workbench:** Rust 1.97.1 debug build, opt-in `frame-pacing-profiler` feature; hidden GPUI debug overlay

## Method

I ran three independent fixed-scene diagnostic launches at each requested client size. Each launch requested redraws for about three seconds, with the existing 240-request bound. No pointer input was sent during a measurement. The full Workbench scene, including its 3D canvas, was redrawn. `hyprctl clients` verified the actual logical client size and native Wayland surface for every run. Each profiler `gpui_draw_journal_events` count matched the `gpui_window_draw_wall_time` sample count. None of the six summaries reported journal loss or a phase-sample overflow.

After each summary, I observed the still-open, static window for three seconds and measured process CPU ticks from `/proc/<pid>/stat` at 100 ticks/s. These coarse process-level samples are separate from draw-phase timings. The profiler is instrumented and may affect draw costs; these measurements are not uninstrumented app performance.

The project began as the built-in `48 V discharge bench`, with Battery selected, `Run #—`, simulation Ready, and no result. No simulation was run and no design input was edited. The post-capture walkthrough used synthetic Hyprland pointer input only to switch Design/Library, scroll panels, select Outbound, then restore Battery. The project was not saved.

## Phase results

The phase figures below are averages of each run's reported statistics; p50 and p95 are averages of the three per-run quantiles, not quantiles pooled from individual frame samples. Ranges show the three run-level means.

| Client | Phase | Mean across runs (range), ms | Mean of run p50s, ms | Mean of run p95s, ms |
|---|---|---:|---:|---:|
| 1000×700 | Request layout | 3.700 (3.683–3.729) | 3.586 | 3.960 |
|  | Prepaint | 26.166 (25.977–26.389) | 25.604 | 26.422 |
|  | Paint | 11.825 (11.775–11.861) | 11.403 | 12.000 |
| 1256×756 | Request layout | 3.832 (3.731–3.920) | 3.716 | 4.123 |
|  | Prepaint | 26.529 (25.909–27.017) | 25.786 | 27.154 |
|  | Paint | 13.170 (12.907–13.318) | 12.680 | 13.467 |

The full `Window::draw` mean across the three run summaries was **42.617 ms** at 1000×700 and **44.772 ms** at 1256×756; the corresponding average of run-level p50s was 41.550 ms and 43.407 ms. The phase means sum to 41.690 ms and 43.531 ms, leaving about 0.93 ms and 1.24 ms outside those phase totals. Against the reported 16.667 ms refresh interval, every run classified zero frames on time; exact late and missed-refresh counts are in the raw summaries.

Prepaint was the largest phase at both sizes, about 26 ms or 61–63% of the measured phase sum. GPUI's named `Workbench` view self-time averaged about 3.69/3.82 ms in request-layout, 1.54/1.60 ms in prepaint, and 11.82/13.16 ms in paint at 1000×700/1256×756. Thus the large whole-window prepaint duration is not attributed to the Workbench view's own measured prepaint work; most of it is in GPUI's element/layout prepaint work that this view-level journal does not name. This localizes the next CPU investigation to the GPUI prepaint phase, while leaving individual element attribution unresolved.

| Client | Independent draws per run | Whole-window `Window::draw` mean across runs | Static CPU over 3 s, per run |
|---|---:|---:|---:|
| 1000×700 | 67, 67, 66 | 42.617 ms | 0.00, 0.01, 0.00 s |
| 1256×756 | 63, 65, 63 | 44.772 ms | 0.01, 0.01, 0.01 s |

At the 100 Hz process tick resolution, 0.01 CPU seconds is one tick, about 0.33% of one core over the three-second observation. These idle samples show that the diagnostic stopped consuming measurable CPU after its redraw loop; they do not measure compositor presentation or GPU activity.

Raw outputs: [all per-run GPUI summaries](raw/), [per-run client/display/idle metadata](raw/), and [aggregate calculations](raw/aggregate.json). The six measurement screenshots show the Workbench at [1000×700](screenshots/1000x700-run1.png) and [1256×756](screenshots/1256x756-run1.png). Artifact hashes are in [checksums.sha256](checksums.sha256).

## UI walkthrough

The Workbench remained visible after each bounded redraw run and did not request another diagnostic batch during the following static observation. The capture screenshots show readable project, viewport, simulation-control, and property regions at both sizes.

At both sizes, the Library tab opened and displayed the built-in model browser with its “More below · scroll or Tab” cue. Returning to Design showed the hierarchy scroll buttons and keyboard guidance. Scrolling the hierarchy revealed Outbound, Return, and Load. Selecting Outbound updated the right inspector; its scroll-down control exposed additional conductor details. I then used the Battery hierarchy shortcut to restore Battery selection. Representative captures: [1000×700 Library](screenshots/walk-1000-library.png), [1000×700 hierarchy after scroll](screenshots/walk-1000-hierarchy-down.png), [1000×700 Outbound properties after scroll](screenshots/walk-1000-outbound-properties-down.png), [1256×756 Library](screenshots/walk-1256-library.png), [1256×756 hierarchy after scroll](screenshots/walk-1256-hierarchy-down.png), and [1256×756 Outbound properties after scroll](screenshots/walk-1256-outbound-properties-down.png). The full set, including before/after selection state, is in [screenshots/](screenshots/).

The initial and final walkthrough views retained the 48 V demo project name, `Run #—`, Ready status, blank result cards, and Battery selection. No simulation ran and no project save occurred. I found no new actionable UI issue in this short pass.

## Interpretation and limits

This captures GPUI CPU wall time for request-layout, prepaint, and paint. The `ViewTiming` rows are self-time values above GPUI's 500 µs floor; ordinary element helper functions do not get names. The app currently has one Workbench window, and the journal's view events do not include a window ID. The reported full-window phases therefore identify the dominant phase but do not say which individual panel element dominates it.

The data does not establish delivered FPS, compositor presentation timestamps, GPU execution duration, or an isolated `gpu_canvas` callback time. The 11.8–13.2 ms paint phase includes both UI painting and `Viewport::draw`; another measurement is needed before attributing it to wgpu. The optional profiler feature adds overhead, and these are debug-build measurements.

## Recommended follow-up tasks

1. Add a bounded CPU timer around the fixed-scene `gpu_canvas` callback/`Viewport::draw` path and compare it with the 11.8–13.2 ms paint phase. Keep CPU submission time labeled separately from GPU execution time.
2. Investigate GPUI element prepaint/layout cost. The 25.98–27.02 ms whole-window prepaint mean substantially exceeds the 1.54–1.60 ms `Workbench.prepaint` self-time. Add narrow attribution for major element groups or named subviews, then optimize one measured contributor and repeat both sizes plus interaction checks.
3. Keep compositor presentation feedback and shared-device GPU timestamp support as separate open P1 #4 work; these captures do not close either gap.

## Cleanup

The temporary Hyprland Lua edit supplied the 1920×1080@60 mode and a floating rule for `com.electrocad.workbench`. After testing, I restored `/home/nick/.config/hypr/hyprland.lua` from the byte-identical backup (SHA-256 `03328c834226cb329247a64d69f87656842162c9dfc17ef3136a845e77ae7fad`) and reloaded Hyprland. The monitor is restored to 3840×2160@30, scale 1; workspace 1 and Ghostty are active; cursor position is restored to (493, 491). No ElectroCAD process remains. No project or simulation state was saved or changed.
