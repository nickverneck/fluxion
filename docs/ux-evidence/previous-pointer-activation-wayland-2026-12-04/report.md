# Results Previous pointer activation at the first sample

## Result

The boundary transition passed at both requested window sizes. One Hyprland-injected pointer click on **Previous** moved the selected report from sample 2 of 2 to sample 1 of 2. Previous became unavailable, focus moved to enabled **Next**, and the Next control showed a visible cyan focus outline.

The control that held focus before the click was **Show exact sample values**, another Results control in the same sample inspector. It remained focused until pointer activation. After the click, AT-SPI reported Next as focused and Previous as disabled. This matches the source policy in `result_sample_focus_target_after_navigation`: focus recovery transfers to Next only when the activated Previous control owns focus at the boundary transition. The native pointer event focuses Previous before its click handler applies that policy.

| Client size | Before | After one injected click | Focus after |
|---|---|---|---|
| 1000×700 | `Sample 2 of 2 · t = 2 s`; Previous enabled; Show exact sample values focused | `Sample 1 of 2 · t = 1 s`; Previous unavailable/disabled; Next enabled | Next focused; cyan outline visible |
| 1256×756 | `Sample 2 of 2 · t = 2 s`; Previous enabled; Show exact sample values focused | `Sample 1 of 2 · t = 1 s`; Previous unavailable/disabled; Next enabled | Next focused; cyan outline visible |

The focus ring was not visible on the AT-SPI-focused details button before activation. After pointer activation, Next had the visible focus outline in both screenshots.

## Simulation and result invariants

At each size the viewport was native Wayland (`xwayland=false`) on workspace 4. The 1000×700 run reached the 2 s target and retained two reports; its initial completion was observed at 545.94 ms. The 1256×756 run independently reached 2 s and retained two reports at 545.75 ms. No design input was changed or saved.

Both chart sets continued to report exactly two retained samples spanning 1–2 s before and after the pointer action. The run remained Run #1. The sample inspector changed from t=2 s to t=1 s; the displayed wire temperatures changed from 25.0037 °C to 25.001855 °C, while the circuit-current and voltage values stayed consistent with the retained samples. Battery, both copper AWG12 2 m conductors, and the 24 Ω load remained unchanged.

The completed run's final ledger remained available after selecting sample 1. The captured ledger shows battery chemical decrease `1.911934e2 J`, battery internal-resistance heat `6.346338e-1 J`, and load energy `1.903902e2 J`. The run summary showed a residual of `-1.943e-14 J` under the displayed **NO LIMIT** tolerance. Sample navigation did not create a new run or reduce the retained report count. The ledger is run-level and remains at the completed run endpoint while the sample inspector selects an earlier report.

## Evidence

- [1000×700 before](01-before-pointer-1000x700.png) · [after](01-after-pointer-1000x700.png) · [pointer and AT-SPI log](pointer-activation-1000.jsonl)
- [1000×700 two-report run completion summary](compact-run-summary.json) · [final energy-ledger and tolerance view](01-results-complete-1000x700.png)
- [1256×756 two-report completion](02-results-complete-1256x756.png) · [before](02-before-pointer-1256x756.png) · [after](02-after-pointer-1256x756.png) · [pointer and AT-SPI log](pointer-activation-1256.jsonl)
- [PID 259162 accessibility state before geometry restoration](pid259162-before-restore.json) · [after](pid259162-after-restore.json)
- [Repeatable pointer driver](pointer_activation_driver.py)

The pointer was synthetic, not physical. Each acceptance result records one `mouse:272` dispatch aimed at the screen-coordinate center of Previous, using Hyprland `hl.dsp.cursor.move` followed by `hl.dsp.send_shortcut`. The implementation of pointer recovery is at [main.rs:18663](/home/nick/dev/fluxion/prototypes/workbench-ui/src/main.rs:18663); the policy is at [main.rs:18292](/home/nick/dev/fluxion/prototypes/workbench-ui/src/main.rs:18292).

During setup, an initial coordinate probe landed on the Wire-temp chart and did not change the sample; it is excluded from the acceptance results. The final pointer coordinates account for the window origin because GPUI's returned AccessKit extents were surface-relative in this session. The authoritative acceptance logs above contain the corrected single click at each size. AT-SPI emitted AccessKit adapter signature warnings during enumeration, but returned the names, enabled states, focus state, and bounds used here.

## Cleanup and pre-existing window

AT-SPI `IsEnabled` was false before the test and was restored to false afterward. The screen-reader preference stayed false. Only the two test workbench processes (PIDs 277322 and 278237) were closed. Workspace 2 is active again.

An early setup command accidentally resized the pre-existing unsaved PID 259162 on workspace 3 from its starting geometry `(100,100), 1256×756` to `(228,128), 1000×700`. I restored it to exactly `(100,100), 1256×756`. Read-only AT-SPI snapshots immediately before and after that correction contain the same 14 design/result rows (`same: True`); the app remains native Wayland on workspace 3. No pointer or keyboard action was sent to that process.

No source or backlog files were changed. The evidence directory contains only this review's logs, screenshots, and helper scripts.
