# Fresh workbench UX critic — round 3

Date: 2026-12-04

## Environment and cleanup

- Hyprland 0.57.2, native Wayland (`xwayland=false`), HDMI-A-1 at 3840×2160, scale 1, 30 Hz, NVIDIA GeForce RTX 3080.
- Disposable debug workbench, floated at `(100,100)`, reviewed at 1000×700 and 1256×756.
- Started from the default 48 V discharge design. No design parameters were edited, no project was saved, and no Open/Save action was invoked.
- Pointer events were compositor-injected with Hyprland Lua. This pass did not exercise a physical pointer, physical scroll wheel/trackpad, keyboard focus, AT-SPI, screen-reader speech, high-DPI scaling, or fractional scaling.
- The workbench was closed without saving. Ghostty was restored as the only client on workspace 1, and the cursor was restored to `(1562,782)`.

The screenshots are native compositor captures. Their dimensions and SHA-256 hashes are recorded in [capture-sha256.txt](capture-sha256.txt).

| Area | 1000×700 | 1256×756 | Result |
|---|---|---|---|
| Project and Design/Library | Checked | Checked | View switching remained usable; no project file was changed. |
| Hierarchy and Properties | Outbound selected; Down revealed Return/Load | Down revealed Return/Load; Load selected | Selection and inspector followed the same role. Scroll used visible controls, not a physical wheel. |
| Viewport | Overlay, +X, Reset | +X, Reset | Camera actions worked; selected role remained unchanged. |
| Short simulation and Results | Single Step to 3 s; three samples | Single Step to 4 s; four samples | Results appeared without waiting for wall-clock simulation time. |
| Sample navigation and energy | Previous to 2 s; ledger/tolerance reached | Previous to 3 s; ledger/tolerance visible | Selected sample changed while cumulative endpoint values stayed fixed. |

## Walkthrough and observations

### 1000×700

1. The default Design view showed the four-role hierarchy, project fields, viewport, selected Battery properties, and simulation controls. See [home](01-1000-home.png).
2. Selecting Outbound updated the inspector while preserving the matching scene highlight. The hierarchy’s pinned Down control revealed Return and Load without moving the viewport or changing the selected Outbound conductor. See [selection](02-1000-outbound-selected.png) and [scrolled hierarchy](03-1000-hierarchy-scrolled.png).
3. Library switched into the built-in component/material browser and retained the selected role in Properties. The lower card continued below the visible pane; this pass did not exercise Library scroll input. See [Library](04-1000-library.png).
4. One Single Step produced the 1 s Results view. Two further Single Step actions reached 3 s; the selected-sample row showed `Sample 3 of 3 · t = 3 s`, and the retained plots showed actual report samples. See [first result](05-1000-single-step-results.png) and [three-sample result](06-1000-three-samples.png).
5. Repeated Results Down-button activation moved from the plots through sample details and the energy ledger to the tolerance panel. The position indicator advanced through `top`, `middle`, and `bottom`; at the bottom the residual tolerance inputs and `Apply & assess` action were visible. See [ledger rows](09-1000-results-ledger.png) and [bottom ledger/tolerance](13-1000-ledger-deeper.png).
6. Previous changed the selected report from 3 s to 2 s while the pinned dashboard and cumulative ledger remained at the 3 s endpoint. The displayed residual remained `−3.198310e−14 J`. See [Previous at ledger bottom](14-1000-previous-at-bottom.png).
7. Returning to Viewport preserved the selected Outbound conductor. The camera overlay opened; +X changed the camera and Reset restored the default perspective. Battery and Outbound remained distinct in the inspector and selection state. See [viewport](15-1000-viewport-return.png), [controls open](16-1000-controls-open.png), [+X](17-1000-positive-x.png), and [Reset](18-1000-reset.png).

### 1256×756

1. After resizing, controls remained inside the viewport and the inspector stayed associated with the selected conductor. See [home after resize](20-1256-home.png).
2. Library and Design switched normally. The hierarchy’s Down control exposed Return and Load; selecting Load updated its matching scene highlight and displayed the editable 24 Ω load resistance and model assumptions in Properties. See [Library](21-1256-library.png), [scrolled hierarchy](22-1256-hierarchy-scrolled.png), and [Load selected](23-1256-load-selected.png).
3. One additional Single Step reached 4 s. Previous selected the 3 s report while the Results position remained at the ledger/tolerance bottom and the cumulative endpoint residual stayed at `2.652349e−14 J`. See [4 s result](24-1256-single-step-results.png) and [Previous at bottom](25-1256-previous-bottom.png).
4. Returning to Viewport retained Load selection. +X produced the positive-X side view; Reset restored the prior perspective with Load still selected. See [viewport return](26-1256-viewport-return.png), [+X](27-1256-positive-x.png), and [Reset](29-1256-correct-reset.png).

## Findings and candidate tasks

No new actionable UI defect reproduced in this pass. The hierarchy navigation controls reached all four roles; the Results controls reached the ledger and tolerance panel; sample navigation remained available while scrolled; cumulative results stayed independent of the selected sample; and the tested viewport actions preserved the selected role.

No new backlog item is proposed because the remaining limits are already tracked:

- **P1 #4:** full native overlay/input matrix, other display sizes and overlays, high-DPI/fractional scale, display pacing, release and distribution review. This pass only adds to the existing evidence; it does not close the gate.
- **P2 #8:** physical mouse-wheel/trackpad delivery. The hierarchy’s visible Up/Down buttons were exercised, not a physical scroll device.
- **P1 #11:** keyboard focus and assistive-technology/screen-reader validation. This pass was pointer-only and did not inspect the accessibility tree or speech.

## Evidence scope

All 23 retained captures are 1000×700 or 1256×756 and have matching hashes in [capture-sha256.txt](capture-sha256.txt). The reported visual checks are direct screenshot observations; no GPU presentation timing, accessibility speech, physical-device behavior, or high-DPI behavior is inferred from them.
