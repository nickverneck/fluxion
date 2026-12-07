# GPUI prepaint attribution evidence audit

**Audit date:** 2026-12-07
**Scope:** Independent read-only audit of `gpui-prepaint-attribution-wayland/`. The source evidence and product code were not changed.

## Result

**Pass. No blocking corrections found.** All 40 entries in `SHA256SUMS.txt` verify. Each of the four instrumented and four control logs has exactly one bounded summary line. Instrumented runs report 60 attribution samples, 0 unavailable, and 4–7 dropped; controls report 0 samples and mark every draw event unavailable, as expected with diagnostics disabled.

All eight corresponding client snapshots contain one ElectroCAD window at the specified logical size (1000×700 or 1256×756), with `xwayland: false`; each also shows the expected Ghostty client. The session record identifies `WAYLAND_DISPLAY=wayland-1`, Hyprland 0.57.2, and scale 1.

## Arithmetic and claims

The three displayed category means sum to the matched 60-sample whole-prepaint mean for all runs, within the report's 0.001 ms display-rounding tolerance:

| Run | Category sum (ms) | Matched whole (ms) | Difference (ms) |
|---|---:|---:|---:|
| 1000 A | 26.186 | 26.186 | 0.000 |
| 1000 B | 25.585 | 25.585 | 0.000 |
| 1256 A | 26.221 | 26.221 | 0.000 |
| 1256 B | 26.187 | 26.188 | -0.001 |

Recomputed across the instrumented runs, `Window::compute_layout` averages 24.329 ms / 25.8855 ms matched whole prepaint (93.99%) at 1000×700, and 24.591 ms / 26.2045 ms (93.84%) at 1256×756. The other category means are 1.5425 and 1.598 ms for bounds plus recursive prepaint, and 0.014 and 0.015 ms for the surrounding remainder. These round to the report's 24.329/24.591 ms, about 94%, 1.543/1.598 ms, and 0.014/0.015 ms.

Control whole-phase means recalculate to 25.5465 ms and 26.6095 ms (reported as 25.547 and 26.610). Instrumented all-event phase means are 25.8185 and 26.168 ms. Differences are +0.272 ms (+1.06%) and -0.4415 ms (-1.66%), matching the report's rounded +0.272 (+1.1%) and -0.442 (-1.7%). The sign change and short, unpaired captures support the report's conclusion that these data do not establish a stable causal timer-overhead estimate.

## Restoration and labels

Before/after snapshots agree on HDMI-A-1 at 3840×2160@30 Hz, scale 1, transform 0, and workspace 1. The desktop client list is Ghostty only both before and after; workspace metadata agrees; cursor is `(493, 491)` both times. The recorded `hyprland.lua` SHA-256 is identical before and after (`03328c834226cb329247a64d69f87656842162c9dfc17ef3136a845e77ae7fad`).

No stale `root_taffy_compute` label appears in the final report, captured logs, or preserved temporary patch. The `root_compute_layout` naming and report's measurement-boundary qualifications are consistent with the captured fields.

## Corrections or blockers

None. The 1256×756 run B category sum differs from its matched whole by exactly 0.001 ms at displayed precision; this is within the explicitly stated rounding tolerance and needs no correction. The report appropriately retains the limitation that these CPU measurements do not include GPU execution or compositor presentation.
