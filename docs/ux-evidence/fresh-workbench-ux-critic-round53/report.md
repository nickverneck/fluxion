# Fresh Workbench UX critic — round 53

**Date:** 2026-12-07 (America/New_York)  
**Revision:** `e5c87347f24f60ecc5a1852f2308b078f199f7c4`  
**Environment:** Hyprland 0.57.2, native Wayland (`xwayland=false`), HDMI-A-1 3840×2160 at 30 Hz and scale 1, RTX 3080.  
**Result:** No new actionable UI/UX defect reproduced. No backlog item was added.

## Walkthrough

The rebuilt current-head Workbench ran in a temporary floating client at 1000×700 and 1256×756 on workspace 3. AT-SPI names, roles, selected states, action targets, and client-relative screenshots were collected. The screen-reader preference remained off; this was not an audible screen-reader or physical input review.

At 1000×700, the default project name and all four Design hierarchy roles were present. AT-SPI selection of Outbound, Return, Load, and Battery updated the matching inspector. The Library tab and camera controls opened; `View from positive X side`, Fit, and Reset actions completed. The selected project and its inputs were not edited.

The default one-hour run completed at 3600 s with 3600 reports. The retained sample was 3600/3600; Previous changed it to 3599 and Next restored 3600. The display showed 1.992 A, 47.841 V, 90.04% SOC, 25.33 °C on both conductors, and a −2.976060e−8 J residual. These are UI observations, not independent physics validation. Scrolling Results reached the ledger and residual-tolerance controls. Switching energy display J → Wh → kWh updated the selected accessible radio and the ledger unit label while retaining joules as the stored unit.

At 1256×756, Results remained readable alongside the selected Return-wire inspector; the three result charts, legend labels, sample navigation, energy units, and final dashboard remained visible. No new clipping or overlap was observed in the tested views.

## Findings and scope

No new task was justified by the reproduced paths. Existing P1 #4 renderer/release checks and P1 #11 accessibility validation remain open; this walkthrough does not close them. Screen-reader speech, physical mouse/keyboard, high-DPI scaling, and other window sizes were not tested. AT-SPI emitted unknown-signature compatibility warnings during tree updates, but the queried names, states, screenshots, and actions succeeded; the warnings were not attributed to a Workbench defect.

## Evidence

- [Initial Design view](initial-design-1000x700.png), [camera overlay](camera-controls-1000x700.png), and [camera reset](camera-reset-1000x700.png).
- [Completed Results at 1000×700](results-top-1000x700.png), [lower Results/tolerance view](results-lower-1000x700.png), [previous sample](results-previous-sample-1000x700.json), and [restored final sample](results-final-sample-restored-1000x700.json).
- [Wh state](results-energy-wh-1000x700.json), [kWh state](results-energy-kwh-1000x700.png), and [Results at 1256×756](results-1256x756.png).
- [AT-SPI capture driver](critic_driver.py), [walkthrough script](run_walkthrough.py), [verified input log](input-log.jsonl), and [cleanup validation](cleanup-validation.txt).
- The app binary SHA-256 is recorded in [binary-sha256.txt](binary-sha256.txt); UI source and build-input hashes are in [source-sha256.txt](source-sha256.txt). `SHA256SUMS` covers this evidence directory except itself.

The Workbench process was closed without saving a project. The original two clients, active workspace, monitor mode/scale, cursor, screen-reader and toolkit-accessibility preferences, AT-SPI state, and Hyprland config hash matched the baseline after cleanup.
