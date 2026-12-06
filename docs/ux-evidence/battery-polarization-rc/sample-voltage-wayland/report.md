# Selected-sample polarization-voltage review — native Wayland

## Setup

Reviewed the rebuilt Workbench on Hyprland 0.57.2, native Wayland
(`xwayland=false`), HDMI-A-1 at 3840×2160 and scale 1. The floating window
was checked at 1000×700 and 1256×756. AT-SPI was enabled for inspection; Orca
was not running.

Opened disposable active Project V6 with `Rp = 0.2 Ω`, `Cp = 30,000 F`, and
the standard two copper AWG12, 2 m conductors. The larger capacitance makes
adjacent late report samples observably different while keeping the same
one-branch model. The built-in one-hour run completed at `t = 3600 s` with
3,600 retained reports. Opened a second Project V6 with the branch disabled
and ran one step to inspect its result wording. No project was saved.

## Results

| Check | Result |
|---|---|
| Initial condition | The Battery inspector visibly shows `Active · Vp(0) = 0 V` with Rp/Cp and units at both sizes. The corresponding AT-SPI panel description includes the initial condition and active model assumptions. |
| Selected endpoint | At 1000×700, sample `3600 of 3600 · t = 3600 s` showed `Vp = 0.17923572 V (endpoint)`; exact details gave `0.1792357153422318 V`. Previous selected `3599 of 3600 · t = 3599 s`, changing the displayed value to `0.17919948 V`; exact details gave `0.1791994754742366 V`. |
| Wide-window navigation | At 1256×756, Next selected sample 3600 at 3600 s and updated Vp back to `0.17923572 V`. The exact selected-sample paragraph, sample time/index, and endpoint label were readable after scrolling the Results panel. No clipping remained when positioned on the value details. |
| Disabled branch | The disabled Battery inspector says `Disabled`. After one step, Results displayed `Polarization voltage: disabled (no branch)` rather than a fabricated branch value. |
| Energy and run invariance | Across the 3599↔3600 sample navigation, run #2 stayed complete at 3600 s. The cumulative battery chemical decrease remained `343289.26177957206 J`; the numerical residual remained `-1.1119141163362656e-9 J`. The exact-sample copy says interval energy totals are reported separately. The project stayed marked `Saved`; no save action was used. |
| Layout | The Battery summary wraps without clipping at 1000×700 and 1256×756. The Results sample card is in its scrollable panel; the pinned sample selector remains visible while scrolling. At 1256×756 the expanded exact paragraph fits across the wider Results content. |

The run’s one-hour values are observations from this UI fixture, not a new
physics validation. Results values came from the selected retained
`StepReport`; sample navigation changed only the selected report. The review
used synthetic Hyprland key input and AT-SPI actions, not physical keyboard
input or audible screen-reader speech.

## Evidence

- [Initial Battery summary, 1000×700](active-open-1000.png)
- [Selected final sample with visible Vp, 1000×700](slow-final-sample-1000.png)
- [Exact sample 3600 details, 1000×700](slow-final-exact-1000.png)
- [Exact sample 3599 details after Previous, 1000×700](slow-sample-3599-exact-1000.png)
- [Exact sample 3599 details after resize, 1256×756](slow-sample-3599-1256-up.png)
- [Sample 3600 exact details, 1256×756](wide-sample-3600-exact-1256.png)
- [Disabled-branch result after one step, 1256×756](disabled-step-result-1256.png)
- [AT-SPI snapshot for active sample 3600](slow-final-exact-1000.json)
- [AT-SPI snapshot after Previous to sample 3599](slow-sample-3599-exact-1000.json)
- [AT-SPI snapshot after Next to sample 3600](wide-sample-3600-exact-1256.json)
- [Disabled project and result snapshot](disabled-step-result-1256.json)
- [Synthetic input log](input-log.jsonl)

## Cleanup

Closed Workbench without saving and removed temporary Project V6 files.
Restored `org.a11y.Status.IsEnabled=false` and
`toolkit-accessibility=false`. The active workspace returned to the original
tiled Ghostty window at `[22, 22]`, size `3796×2116`; the monitor remained at
3840×2160, scale 1. Before/after snapshots are included in this directory.
