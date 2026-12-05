# Native Wayland route-measurement resize review

**Date:** 2026-12-05 (America/New_York)  
**Result:** Passed at 1256×756 → 1000×700 → 1256×756. The already-computed Outbound P2→P3 measurement stayed visible after both resize directions without another Measure action. Manual Properties scrolling away from the result remained respected across both sizes.  
**App:** `/home/nick/dev/fluxion/target/workbench-ui/debug/electrocad-workbench-prototype`, SHA-256 `b72d6a4486d93e79d056fcb7811251e2b7cebc29796143adcbc28e1c1cd8905a`; native Wayland (`xwayland=false`).  
**Compositor:** Hyprland 0.57.2, HDMI-A-1 at 3840×2160, 30 Hz, scale 1; workspace 1.  
**Input:** Hyprland-injected pointer and keyboard events; no physical input or screen-reader speech test.

## Setup

The initial desktop state was Ghostty only on workspace 1, scale 1, cursor `(158,0)`. The temporary V3 routed project was opened from `/tmp/electrocad-route-measurement-round47.json` and was never saved. It used the same three-point 3 m routes at 1000×700 and 1256×756:

- Outbound: `(0,0,0) → (0,0,2) → (1,0,2)` m.
- Return: `(0,0.05,0) → (0,0.05,2) → (1,0.05,2)` m.

The project SHA-256 and route summary are recorded in [fixture metadata](temp-project-summary.json). The initial loaded project remained marked **SAVED PROJECT** throughout the measurement and resize workflow.

## Measurement and resize

At 1256×756, I selected Outbound P2/3 at `(0,0,2) m`, entered target point `3`, and clicked Measure once. Before measuring, Run #1 had completed at 3600 s with 3,600 reports. The run summary showed 1.991 A final current, 47.841 V final terminal, 90.05% final SOC, 25.33 °C wire temperature, and `8.961e-9 J` residual. See [completed run before measurement](run-complete-1256x756.png).

The read-only measurement displayed a 1 m 3D chord and a 1 m centerline path from P2 to P3. The selected role/point and target remained Outbound P2/3 and 3. See [measurement before resize](measurement-before-resize-1256x756.png).

I resized the same app window to 1000×700, waited for layout to settle, and did not click Measure again. The full result remained visible with the same P2/3 source, target 3, 1 m chord, and 1 m centerline path. The header still showed Run #1; Results still showed sample 3600 of 3600, and the final dashboard values and residual were unchanged. See [measurement after shrinking](measurement-after-shrink-1000x700.png).

After resizing back to 1256×756, the same P2→P3 result remained visible without recomputation. See [measurement after expanding](measurement-after-expand-1256x756.png).

The Results view also retained the completed run and its ledger after the resize. The visible ledger reported approximately `3.423992e5 J` load energy, `2.222120e1 J` aggregate wire stored-heat change, `4.331228e2 J` net wire-to-ambient convection, and `8.961194e-9 J` numerical residual; no second run was started. See [Results ledger after resize](results-ledger-bottom-1000x700.png).

## Manual-scroll behavior

After the automatic reveal passed, I used the Properties Up control until the measurement card was fully outside the visible panel. Resizing to 1000×700 and back to 1256×756 did not jump Properties back to the card. The selected P2 point, target field, saved project, Run #1, and result dashboard remained present. See [card manually scrolled away](manually-scrolled-away-1256x756.png), [after shrinking](manual-scroll-after-shrink-1000x700.png), and [after expanding](manual-scroll-away-after-expand-1256x756.png).

The input log contains exactly one Measure click before the resize sequence; later events are window resize, Properties scrolling, Results scrolling, and a tab switch. No project edit, simulation action, camera-control action, or save occurred. A 1256×756 viewport capture after the resize still showed Outbound P2 selected; direct internal camera state is not exposed by the native UI, while TestPlatform state-invariant coverage compares the camera value directly.

## Cleanup and limits

The Workbench was terminated without saving. The temporary project was removed. After cleanup, Hyprland again showed only the original Ghostty client on workspace 1; HDMI-A-1 remained at 3840×2160 and scale 1, and the cursor returned to `(158,0)`. Before/after compositor snapshots are included.

This is a synthetic-input visual review of the pinned native Wayland build at scale 1. It does not establish physical pointer/keyboard behavior, spoken screen-reader output, or display presentation timing. Native UI showed the same project, selected point, completed run, report count, final metrics, and ledger values across the measurement/resize sequence. The automated suite separately checks exact project, camera, run, ledger, report, plot, and measurement-state identity.

## Evidence index

- `measurement-before-resize-1256x756.png`, `measurement-after-shrink-1000x700.png`, `measurement-after-expand-1256x756.png`: result visibility across resize without another Measure click.
- `run-complete-1256x756.png`, `results-ledger-bottom-1000x700.png`: completed Run #1 and ledger values.
- `manually-scrolled-away-1256x756.png`, `manual-scroll-after-shrink-1000x700.png`, `manual-scroll-away-after-expand-1256x756.png`: preserve user-selected Properties scroll position.
- `source-p2-target3-1256x756.png`, `viewport-after-resize-1256x756.png`: selected source/target and viewport after resize.
- `clients-*.json`, `monitors-*.json`, `workspace-*.json`, `cursor-*.txt`: compositor geometry and cleanup state.
- `input-log.txt`: exact synthetic input and resize actions; `binary-sha256.txt`: tested build identity.
- `sha256-manifest.txt`: SHA-256 for all other evidence files in this directory.
