# Large-history Results focus latency — native Wayland

## Finding

Keyboard focus became measurably slower with 700,000 retained reports. Hyprland's synthetic shortcut call returned in 5–9 ms, while AT-SPI reported the focus change 329–659 ms later in isolated/settled high-history checks. With the matched 3-report, 1000 Ah setup, focus events arrived in 133–268 ms and all moves in the 300 ms sequence completed before the next key.

One isolated high-history Tab stayed on **Show Results view** at the 300 ms checkpoint. The first poll showing **Current chart** came at +655.3 ms; its AT-SPI focus-gained event arrived at +658.8 ms. No further key was sent during that interval. The workbench process used about 690 ms of CPU time during the 655 ms window, so this was not just slow polling or a long `hyprctl` command. These measurements identify delay after shortcut dispatch, but they do not separate GPUI event processing, rendering, AccessKit publication, and AT-SPI transport.

## Setup and state

The test ran natively on Hyprland 0.57.2 / Wayland, scale 1, on a 3840×2160 logical display. The workbench was floated at 1256×756 on workspace 3. Workspace 2 was restored as active afterward; other windows remained in their recorded workspaces.

The in-memory project was the built-in **48 V discharge bench**: 48 V battery, 0.08 Ω internal resistance, 1000 Ah capacity, 24 Ω load, and two 2 m copper AWG 12 conductors. The simulation used fixed 1 s steps. Capacity was edited in memory to permit the 700,000 s run. No project was saved.

The matched short baseline completed at 3 s with 3 reports. The first high-history run completed as **Run #2**; after its tool launcher session ended, the app closed and its in-memory run was lost. There was no matching core dump. I relaunched the workbench detached from the tool session and repeated the high-history run as **Run #1**; this final run remains open and unsaved on workspace 3. Both high-history runs showed 700,000 reports at 700,000 s. The final run completed in about 38.6 s wall time.

The final screenshot shows the actual run header and retained report count: [Run #1, 700,000 reports](high-isolated-before.png). At completion the UI showed 61.27% SOC, 1.992 A, 47.841 V terminal voltage, 25.33 °C conductor temperatures, and a 1.553e−3 J residual with no configured tolerance. Those are UI state checks, not additional validation of the model.

## Focus measurements

Times use `CLOCK_MONOTONIC` nanoseconds. Each shortcut start was sampled immediately before `hyprctl eval send_shortcut`; return was sampled after the command completed. Focus events came from an AT-SPI listener subscribed to `object:state-changed:focused` and running a GLib main loop. State polling sampled the relevant focusable nodes every 50 ms. Event times are when the listener callback received the event.

### Matched 3-report baseline

The short baseline used the same 48 V / 24 Ω / 1000 Ah design as the high-history run.

| Sequence spacing | Focus-gained event latency | Result |
| --- | ---: | --- |
| 300 ms | 267.7, 169.7, 136.1 ms | Results → Current → Results → Current completed before each next key |
| 1 s | 135.4, 133.8, 133.1 ms | Current → Terminal/load → Current completed as expected |

Logs and captures: [matched short timing](full-timing.log), [300 ms sequence](matched-short-rapid.png), [1 s sequence](matched-short-settled.png).

### 700,000-report rapid sequence

I ran the same Tab → Shift+Tab → Tab sequence three times, spacing each shortcut start by 300 ms. The app began each repetition with **Show Results view** focused. In all three repetitions, the first Tab still left that button focused at the 300 ms checkpoint. Later events arrived during a subsequent key window, so downstream focus did not reliably match the key just sent:

| Repetition | Key | Focus at 300 ms / event in that key window |
| --- | --- | --- |
| 1 | Tab | Results button; no focus-gained event |
| 1 | Shift+Tab | Results button; no focus-gained event |
| 1 | Tab | Current chart; focus event at +49.6 ms |
| 2 | Tab | Results button; no focus-gained event |
| 2 | Shift+Tab | Current chart at +15.5 ms, inconsistent with the state at dispatch |
| 2 | Tab | Results button at +41.2 ms, inconsistent with the state at dispatch |
| 3 | Tab | Results button; no focus-gained event |
| 3 | Shift+Tab | Current chart at +22.0 ms, inconsistent with the state at dispatch |
| 3 | Tab | Results button at +31.9 ms, inconsistent with the state at dispatch |

After the sequences settled, AT-SPI reported Current focused. The visible Current chart focus ring is in [repetition 3](high-rapid-rep-3.png) and [final focus](high-final-focus.png). Full timestamps, observed focus states, and events are in [the three repetitions log](high-rapid-repetitions.log).

### 700,000-report settled and isolated checks

With 1 s between keys, all three transitions completed in the intended order:

| Transition | Focus-gained event latency |
| --- | ---: |
| Results → Current | 329.5 ms |
| Current → Terminal/load | 343.1 ms |
| Terminal/load → Current | 349.7 ms |

See [settled timing log](high-settled-timing.log) and [final focus capture](high-settled-final-focus.png).

In the isolated check, one Tab was sent from **Show Results view** and no more keys were sent for 1 s. Dispatch returned in 8.42 ms. At the 300 ms checkpoint (sampled at +328.9 ms), focus was still on the Results button. The first poll that showed Current was at +655.3 ms; the AT-SPI focus-gained callback arrived at +658.8 ms. At 1 s, AT-SPI focus and the visible focus ring both showed Current.

The app accumulated about 690 ms of CPU time between the 300 ms and 1 s snapshots, over a 655 ms wall-time interval. `/proc/<pid>/stat` uses 10 ms ticks here, so this is approximately one CPU core for that interval. Full data are in [the isolated-run log](final-isolated-run.log); screenshots at the checkpoints are [300 ms](high-isolated-tab-300ms.png) and [1 s](high-isolated-tab-1s.png).

## Interpretation and limits

The short and high-history tests use the same synthetic input path. A 5–9 ms dispatch call followed by a 329–659 ms focus event is evidence that `hyprctl` command execution is not the whole delay. The 50 ms state polls agree with the AT-SPI events, and the isolated Tab rules out a later key in that sequence as the trigger. Application CPU use supports an application-side workload, but no compositor input timestamp or GPUI render/event trace was collected; compositor delivery, AccessKit publication, and AT-SPI transport are not individually isolated.

The tested executable was built at 01:56 from revision `956fe07`. In that tested revision, static inspection shows `results_panel` collected full-length current, voltage, and temperature series from the reports on each render; `plot_panel` recomputed each chart range and rebuilt its time vector; and `chart_sample_indices` traversed each plotted series. These are O(N) allocations/scans in the retained report count and are plausible workload sources, not a measured causal profile.

The current working tree has later, uncommitted plot-data changes: it caches immutable result plot inputs with `OnceLock` and caches sample-envelope indices by chart width. Those changes were not in the measured binary and have not yet been validated against this scenario. The implementation agent should validate the new cache against this exact high-history focus test.

AT-SPI `IsEnabled` was temporarily enabled during the live listener session and restored to `false`. GSettings `toolkit-accessibility` was restored to its initial `true`; screen-reader preference remains `false`. The final workbench stays open on workspace 3 with unsaved test state; workspace 2 is active.

## Evidence files

- [Final isolated 700,000-report run log](final-isolated-run.log)
- [Three 300 ms high-history repetitions](high-rapid-repetitions.log)
- [One-second high-history transitions](high-settled-timing.log)
- [Matched short/high setup and short traversal](full-timing.log)
- [Workspace and client snapshots before](workspaces-before.json), [after](workspaces-after.json), [clients before](clients-before.json), [clients after](clients-after.json)
- [Restored workspace and accessibility state](cleanup-state.txt)
