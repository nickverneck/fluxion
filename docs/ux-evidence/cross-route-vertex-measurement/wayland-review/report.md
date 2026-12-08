# Cross-route saved-vertex measurement: native Wayland review

**Date:** 2026-12-08
**Environment:** Hyprland 0.57.2, native Wayland, HDMI-A-1 at 3840×2160 / 30 Hz / scale 1.
**Client:** ElectroCAD Workbench; `xwayland=false`; 1000×700 and 1256×756 logical pixels.

## Method

I launched `./prototypes/workbench-ui/run.sh` on workspace 3, opened the existing [70-point routed V3 fixture](../../selected-point-context-wayland-2026-12-01/70-point-outbound-route.json), and ran the built-in model to completion at 3600 s with 3600 retained reports. The selected route measurement used saved Outbound P1 and target point P2. I exercised pointer and AT-SPI activation, inspected AccessKit names/roles/focus/descriptions, and checked sequential Tab movement at 1256×756. The same running client was tested at both sizes.

No design inputs or project file were edited or saved. Measurement and target-route changes were view-only. The Workbench was closed without saving after the review.

## Findings

### Pass: target route is discoverable and keeps focus

The compact inspector shows a `Same route` / `Other route` control beside the measurement controls. Activating it by pointer at 1000×700 or AT-SPI at 1256×756 keeps visible focus on the control and updates its accessible name to `Measurement target route: Return` or `Measurement target route: Outbound`. The accessible description identifies the target and says switching clears the previous measurement. The target number field also updates its accessible name and range to the selected route, for example `Target Return route point number` with a range of 1–2.

At 1256×756, sequential Tab from the focused route control reaches the target point field, then the Measure button. Both stops expose focused state in the AT-SPI snapshots. The selector and result remain in the Properties panel without clipping at either supported size.

### Pass: same-route and cross-route results have distinct meanings

Same-route Outbound P1→P2 retains both the 3D chord and centerline path: each is about 25.5147 cm for this single segment. The result card labels both values and exposes the full-precision SI values in its accessible description.

Outbound P1→Return P2 reports only a 3D straight-line separation of about 1.0198 m. No centerline path is shown. The visible result says geometric distance alone does not imply contact or electrical connectivity; the accessible description includes the exact `1.0198039027185570e0 m` value and the same caveat. Switching the target route or changing its point input removes the prior result until the user measures again.

At 1000×700, the complete cross-route result and its caveat fit within Properties. At 1256×756, the same-route and cross-route cards also fit with the selected route context and controls visible. See the paired screenshots and full AT-SPI snapshots linked below.

### Pass: project and simulation results remain unchanged

Comparisons of the selected-Outbound baseline with the post-measurement state at both sizes show identical project title, selected hierarchy role, completed-run status, energy display unit, ledger boundary description, all ledger entries, and final metrics. The run remained at 3600 s / 3600 reports; the ledger residual stayed `1.9217623048461974e-9 J`. The exact comparisons are in [the 1000×700 state comparison](state-comparison-1000.json) and [the 1256×756 state comparison](state-comparison-1256.json).

### Input limit: native Enter/Space activation was inconclusive

Hyprland `send_shortcut` moved Tab focus correctly, but its injected Enter and Space did not activate the selector. A temporary evdev `UInput` keyboard could not open its generated event device (`device=None`), so that sequence did not provide a reliable native keyboard test. Pointer and direct AT-SPI actions did activate the selector and retained visible focus. Physical keyboard input and spoken screen-reader output were not tested; the existing TestPlatform coverage for Enter and Space remains the evidence for those activation paths. This is an input-injection limitation, not a confirmed product defect, so I added no backlog item.

## Evidence

- [Workbench after the one-hour run at 1000×700](complete-run-1000.png) and [its accessible tree](complete-run-1000.json)
- [Outbound selected before measurement](outbound-selected-1000.png)
- [Pointer switched to Return at 1000×700](target-other-pointer-1000.png)
- [Same-route measurement at 1000×700](same-route-measured-1000.png) and [1256×756](same-route-measured-1256.png)
- [Cross-route measurement at 1000×700](cross-route-measured-1000.png) and [1256×756](cross-route-measured-1256.png)
- [Old result cleared after route change at 1000×700](cross-route-selected-1000.png), [point edit state](target-number-2-1000.png), and [AT-SPI route change at 1256×756](target-same-atspi-1256.png)
- [Tab route→target field](tab-from-route-to-input-1256.json) and [target field→Measure](tab-from-input-to-measure-1256.json)
- [Keyboard injection attempts](keyboard-events.jsonl) and [full interaction log](input-log.jsonl)
- [Desktop/accessibility baseline](before.json) and [verified restoration](after.json)
- [SHA-256 manifest](sha256sums.txt)

## Restoration

The Workbench process used for this review was closed without saving. Only the original Ghostty and Chrome clients remained. Workspace 2, cursor `(353,295)`, monitor mode/scale, and Hyprland configuration hash match the baseline. Toolkit accessibility, AT-SPI, and screen-reader preferences were restored to false. The state snapshots are in [before.json](before.json) and [after.json](after.json).
