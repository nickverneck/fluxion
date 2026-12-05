# Live Wayland monitor-scale transition

**Date:** 2026-12-04
**Scope:** P1 #4 runtime fractional-scale transition check.
**Environment:** Hyprland 0.57.2, native Wayland, HDMI-A-1 at 3840×2160/30 Hz.
**Client:** `electrocad-workbench-prototype`, PID 124484, `xwayland: false` throughout.

## Procedure and result

Launched with `./prototypes/workbench-ui/run.sh`. The same client was floated on workspace 3 at global logical position `(100,100)`, size `1000×700`. Starting at monitor scale 1.25, then changing the monitor scale while the client remained open, produced stable captures at all three factors:

| Scale | Derived monitor logical extent | Client logical geometry | Capture dimensions | Result after settled capture |
| --- | --- | --- | --- | --- |
| 1.25 | 3072×1728 | `(100,100)`, 1000×700 | 1250×875 | Viewport rendered; synthetic click at `(650,350)` selected Load. |
| 1.5 | 2560×1440 | `(100,100)`, 1000×700 | 1500×1050 | Same PID and logical size; viewport rendered; click at `(490,460)` selected Battery. |
| 1.0 | 3840×2160 | `(100,100)`, 1000×700 | 1000×700 | Same PID and logical size; viewport rendered; click at `(650,350)` selected Load. |

The selected role, 3D highlight, and Properties inspector agreed in each post-click capture. At 1.5 and 1.0, the test verifies geometry picking after the live output-scale change. These are settled captures taken about one second after each compositor update; intermediate frames were not sampled.

Exact monitor commands, window placement, and pointer events are recorded in [input-log.txt](input-log.txt). Per-scale `hyprctl` client/monitor snapshots and the six screenshots are included with [SHA-256 hashes](sha256sums.txt).

No properties were edited, no project was saved, and no simulation was started. Pointer events were synthetic through Hyprland Lua; no physical input was used. This run did not test a 1256×756 client or camera orbit across the scale changes.

## Restoration

The Workbench closed after the final scale-1 pick. HDMI-A-1 is restored to 3840×2160 at 30 Hz, scale 1. Workspace 1 and cursor `(1561,782)` match the pre-test snapshots. Only the original Ghostty client remains on workspace 1.

## Captures

- [Initial scale 1.25](01-start-scale-1.25.png) and [Load picked at 1.25](02-pick-scale-1.25.png)
- [Same process after changing to 1.5](03-live-scale-1.5.png) and [Battery picked at 1.5](04-pick-scale-1.5.png)
- [Same process after restoring scale 1](05-live-scale-1.0.png) and [Load picked at 1.0](06-pick-scale-1.0.png)
