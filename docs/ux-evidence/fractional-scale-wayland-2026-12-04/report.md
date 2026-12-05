# Native Wayland fractional-scale check

**Date:** 2026-12-04
**Scope:** P1 #4 direct-wgpu Workbench high-DPI smoke check
**Reviewer:** [fresh independent evidence review](review.md).

## Setup

The rebuilt Workbench ran as a native Wayland client under Hyprland 0.57.2 (`xwayland: false`). HDMI-A-1 remained at 3840×2160, 30 Hz. The monitor scale was temporarily set from 1 to 1.25 using the exact command in [scale-command.txt](scale-command.txt). Hyprland reported a 3072×1728 logical monitor extent at that scale.

The application opened at 1000×700 logical pixels and was resized in the same run to 1256×756 logical pixels. `grim` captures of those client bounds measured 1250×875 and 1570×945 physical pixels respectively, matching 1.25× in both dimensions. The compositor client observations and monitor snapshot are included in [client-observations.txt](client-observations.txt) and [monitor-scale-1.25.json](monitor-scale-1.25.json).

## Results

At 1000×700, the first capture shows the initialized viewport and primary panel layout. A synthetic click selected Load. A separate canvas drag changed the camera: use the `orbit-external-before` and `orbit-external-after` captures. A different attempted drag pair (`orbit-before`/`orbit-after`) is byte-identical and provides no evidence of a camera change; it is not used for that claim.

At 1256×756, the same client resized and redrew. The capture shows Outbound wire selected after a synthetic geometry click. The `orbit-before` and `orbit-after` captures show a changed camera view.

The central viewport and main panel boundaries remained visible at both sizes. The Properties panel has content extending below its visible area, so this check does not claim that every inspector field was simultaneously visible or that every scroll path worked.

| Logical client size | Physical capture | Checked behavior |
| --- | --- | --- |
| 1000×700 | 1250×875 | Initial viewport; Load selection; camera orbit from the verified external before/after pair |
| 1256×756 | 1570×945 | Live resize/redraw; Outbound wire selection; camera orbit |

All pointer actions were synthetic through Hyprland. No project values were edited, no project was saved, and no simulation was started. No rendering defect was reproduced, so this check required no source change.

## Limits and independent review

This verifies starting the application at 1.25 scale and resizing it while that scale remains active. It does **not** verify changing the monitor scale while the application is running, other fractional factors, physical pointer input, presentation pacing, or complete property-panel reachability.

The independent reviewer verified the PNG dimensions, SHA-256 hashes, visible selection states, camera-change pairs, and compositor restoration. The raw [protocol trace](protocol-client.log) contains fractional-scale traffic but does not reliably bind that traffic to the Workbench's target-size buffers; this report makes no protocol-negotiation claim.

## Restoration

The Workbench process was closed. HDMI-A-1 was restored to 3840×2160 at 30 Hz and scale 1. Workspace 1 and the cursor at `(1561, 782)` match the saved pre-test state in [workspace-before.json](workspace-before.json) and [cursor-before.txt](cursor-before.txt). The restored monitor state was independently checked.

## Captures

- [Initial 1000×700 view](first-1000x700.png)
- [Load selected at 1000×700](after-load-pick-1000x700.png)
- [1000×700 camera before](orbit-external-before-1000x700.png) and [after](orbit-external-after-1000x700.png)
- [Resized 1256×756 view](resized-1256x756.png)
- [Outbound wire selected at 1256×756](after-wire-pick-1256x756.png)
- [1256×756 camera before](orbit-before-1256x756.png) and [after](orbit-after-1256x756.png)
- [SHA-256 manifest](SHA256SUMS.txt)
