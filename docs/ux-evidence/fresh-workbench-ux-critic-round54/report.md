# Fresh Workbench UX critic — round 54

**Date:** 2026-12-08 (America/New_York)  
**Revision:** `ce0cbceedc8f11cb474a52c0c3ae8b20d12303d5` (`ce0cbce`)  
**Environment:** Hyprland 0.57.2, native Wayland (`xwayland=false`), HDMI-A-1 3840×2160 at 30 Hz and scale 1, RTX 3080.  
**Result:** No new actionable UX issue was reproduced. Backlog unchanged. Closed P2 #54, P2 #55, and P3 #56 showed no regression.

## Walkthrough

A temporary Workbench process ran on workspace 3 at 1000×700 and 1256×756. The prior desktop had no Workbench; it was closed without saving. The built-in default fixture completed one hour with 3600 retained reports. At 3600 s the UI showed 1.992 A, 47.841 V, 90.04% SOC, 25.33 °C on both wires, and a cumulative energy residual of −2.976060e−8 J. Previous/Next changed the selected sample from 3600 to 3599 and back. J, Wh, and kWh display choices updated their selected state and readouts.

The initial project hierarchy exposed Battery, Outbound wire, Return wire, and Load; selecting each updated the corresponding inspector. Library and camera controls opened, and +X, Fit, and Reset activated. The compact project-name field is visually shortened at 1000×700, while the full name appears at 1256×756. No project/model edits or project saves were made.

At 1000×700, the three charts, pinned sample row, energy display controls, and final dashboard were readable. At 1256×756, the charts and Return-wire inspector remained visible without overlap. Lower Results content scrolls within its pane; the pinned Ledger and Tolerance actions expose those destinations without changing the selected report or cumulative ledger.

Field was tested with injected keyboard Enter and AT-SPI activation. At both sizes it revealed the local preview and left focus on the selected Outbound radio. The position indicator read `middle`; Up and Down were enabled. The report stayed at sample 3600/3600, and the displayed ledger residual remained unchanged. Ledger navigation exposed cumulative terms beginning with battery chemical decrease and internal-resistance heat; Tolerance navigation exposed the joule inputs, Apply action, and the complete residual explanation. At 1000×700 and 1256×756 these destinations fit the Results pane. The wide Field view’s longer provenance continues below the fold in the scrollable pane; its metrics and model caveat were visible.

For an active-run responsiveness check, the target was temporarily set to 1,000,000,000 s and Run Until started. While it ran, the app accepted Results-tab activation and refreshed its sample to report 34,345 at 34,344.3226 s. A native Wayland capture at 1256×756 showed the active-run status and Pause/Cancel controls. The process was then terminated during cleanup; the app-level Cancel action was not independently activated in this review.

## Findings and scope

No new follow-up task was justified. The position indicator after Field was exposed through AT-SPI as `Results scroll position: middle`; an initial harness check expected the bare word `middle`, then was corrected. This was an evidence-script label mismatch, not a product defect. Home/End were sent while focus was outside the Results tab, so those two shortcuts are not claimed as validated here. Earlier #54–56 coverage remains the source for the additional activation paths and idle-redraw checks.

This review used compositor-created Wayland windows, AT-SPI actions, and virtual evdev keyboard input. It did not use a physical mouse/keyboard, enable a screen reader, test spoken output, or test high-DPI/fractional scaling. The screen-reader and toolkit-accessibility preferences were off before and after. The AT-SPI bus emitted unknown-signature compatibility warnings during tree updates, but queried names, states, and actions succeeded.

## Evidence

- [Initial 1000×700 hierarchy and inspector](initial-design-1000x700.png), [Library](library-1000x700.png), and [camera controls](camera-controls-1000x700.png).
- [Completed Results at 1000×700](results-top-1000x700.png), [ledger/residual view](results-lower-1000x700.png), and [1256×756 Results and inspector](results-1256x756.png).
- [Keyboard Field activation at 1000×700](deep-field-keyboard-enter-1000x700.png), [AT-SPI Field activation at 1000×700](deep-field-atspi-click-1000x700.png), and [AT-SPI Field activation at 1256×756](deep-field-atspi-click-1256x756.png).
- [Pinned ledger at 1000×700](deep-ledger-destination-1000x700.png), [pinned tolerance at 1000×700](deep-tolerance-destination-1000x700.png), and [pinned tolerance at 1256×756](deep-tolerance-destination-1256x756.png).
- [Active long Run Until at 1256×756](deep-long-run-active-1256x756.png), [AT-SPI state snapshot](deep-field-atspi-click-1000x700.json), and [walkthrough input log](input-log.jsonl).
- The [walkthrough driver](critic_driver.py), [first-pass script](run_walkthrough.py), [targeted script](extended_walkthrough.py), console captures, source hashes, binary hash, and desktop cleanup snapshots are included. `SHA256SUMS` covers the evidence files except itself.
