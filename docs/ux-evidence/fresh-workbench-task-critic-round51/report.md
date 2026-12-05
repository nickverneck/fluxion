# Fresh native Wayland Workbench task review — round 51

**Date:** 2026-12-05 (America/New_York)  
**Result:** Completed an end-to-end task in the live Workbench: inspected the default discharge design, ran one simulated hour, selected the outbound conductor, inspected the retained sample and energy ledger, and checked the minimum-size layout. The UI made the reduced-order assumptions, energy boundary, signed convection, and `NO LIMIT` tolerance state visible. No new interaction defect was reproduced. One product gap was confirmed: cumulative energy values are presented only in joules, while the ElectroCAD project requirements call for J/Wh/kWh display conversions. A distinct P2 task was added as backlog item 33.

## Environment

- Revision: `52b0db8a960aca8f13bebabc5bfd6b01a96333a6`; prototype binary SHA-256: `b72d6a4486d93e79d056fcb7811251e2b7cebc29796143adcbc28e1c1cd8905a`.
- Launched with `./prototypes/workbench-ui/run.sh` using Rust 1.97.1.
- Hyprland 0.57.2, native Wayland (`xwayland=false`), HDMI-A-1 3840×2160 at 30 Hz and scale 1. The floating app window was tested at `(100,100)` with 1256×756 and 1000×700 logical sizes.
- AT-SPI actions and tree snapshots plus Hyprland window sizing were used. No physical pointer/keyboard or spoken screen-reader output was tested. The screen reader stayed disabled. Toolkit accessibility and AT-SPI `IsEnabled` were temporarily enabled for inspection and restored to `false`.

## Walkthrough

Started the unmodified `48 V discharge bench` demo. The visible model cues identified it as **REDUCED-ORDER · SOURCE-BACKED MATERIAL PROFILES · APPROXIMATE**; the viewport said **3D PREVIEW · NOT TO SCALE**. Selecting Outbound changed both hierarchy and inspector selection while the completed simulation remained available. The inspector identified copper IACS, AWG 12, a 0–200 °C profile range, 3.309 mm² bare area, and a nominal bare diameter; it also explicitly excluded insulation from that diameter.

Activated **Run 1 hour** through its AT-SPI action. The run reached 3600.000 s and retained 3600 one-second reports; the completed state was visible less than one second after activation. The results view showed the selected sample as 3600/3600 at 3600 s and plotted current, terminal/load voltage, and separate outbound/return wire temperatures. **Show exact sample values** exposed the retained `StepReport` values without changing the rounded dashboard:

- Current: 1.9915955384195454 A
- Battery terminal voltage: 47.84067235692643 V
- Load voltage: 47.79829292206909 V
- Both wire temperatures: 25.327233609875993 °C (end-of-step)
- Dashboard state of charge: 90.04%

The Results navigation indicated **Home: plots · End: ledger + tolerance** and provided bounded scroll controls. At both window sizes, scrolling exposed the energy boundary explanation and ledger entries. The panel stated that the boundary stores battery chemical energy and both wire thermal nodes; battery internal-resistance heat and load energy leave; wire-to-ambient convection is signed, with negative values meaning ambient heat enters the wires. The aggregate wire terms were not attributed to individual conductors.

The final ledger reported:

| Entry | Value shown by AT-SPI |
|---|---:|
| Battery chemical decrease | 344147.72773962107 J |
| Battery internal-resistance heat | 1142.338527279642 J |
| Load energy | 342701.5581839193 J |
| Wire stored heat · aggregate | 14.827233644932315 J |
| Net wire-to-ambient convection · aggregate | 289.0037948069944 J |
| Numerical residual | −0.00000002976059931825148 J |

The tolerance fields were blank and the status was **NO LIMIT · choose and apply both tolerances**. The panel explicitly said that its assessment applies only to this residual and does not validate model fidelity; no pass/fail result was shown without user-entered tolerances.

## Finding and task

The live dashboard and every ledger entry expose energy only in joules. This is unambiguous and preserves SI accounting, but it misses the requested Wh/kWh presentation for practical energy comparisons. The task is recorded at [P2 workbench UX follow-up item 33](../../backlog.md), scoped to display conversion while preserving joule storage, accounting, residual, and tolerance semantics. This is a missing presentation capability, not a numerical-conservation defect.

No separate issue was filed for the shortened project-name field at 1000×700: it visibly marks its truncation, and the existing backlog item 15 covers full-value inspection. No project/design values were edited or saved; the simulation and selected role were in-memory only.

## Screenshots and raw evidence

- [Initial design at 1256×756](initial-view-1256x756.png)
- [Completed one-hour Results view at 1256×756](run-complete-results-1256x756.png)
- [Exact retained sample disclosure](exact-sample-values.png)
- [Ledger and tolerance controls at 1256×756](energy-tolerance-controls.png)
- [Ledger mid-scroll at 1256×756](results-scroll-3.png)
- [Tolerance controls at 1000×700](energy-controls-1000x700-bottom.png)
- [Residual/bound explanation at 1000×700](energy-controls-1000x700.png)
- [Outbound selection and 3D-preview assumptions at 1000×700](outbound-selected-1000x700.png)
- `*-tree-*.json` files preserve the AT-SPI nodes, names, descriptions, bounds, selected states, and values; `task-log.jsonl` records actions and timestamps; before/after compositor and accessibility state snapshots document cleanup.

## Cleanup

Closed only the Workbench process launched for this review. Hyprland again contained only the original Ghostty client on workspace 1; its original `(22,22)` position and 3796×2116 size, cursor `(600,265)`, monitor scale, and workspace were unchanged. Toolkit accessibility, AT-SPI `IsEnabled`, and screen-reader settings were all `false` after cleanup. No fixture or project file was created, opened, or saved.
