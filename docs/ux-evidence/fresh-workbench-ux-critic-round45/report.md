# Fresh native Wayland Workbench walkthrough — round 45

**Date:** 2026-12-05 (America/New_York)  
**Build inspected:** `/home/nick/dev/fluxion/target/workbench-ui/debug/electrocad-workbench-prototype`  
**Build SHA-256:** `ef140c5403bab5329d03334f934f29ae5ba1810cd25cc63f65ad9efd4a650926`  
**Build timestamp/size:** 2026-12-05 12:50:29 -0500; 102,566,600 bytes  
**Compositor:** Hyprland 0.57.2, HDMI-A-1 at 3840×2160, 30 Hz, scale 1  
**App protocol:** native Wayland (`xwayland=false`)  
**Client sizes:** 1000×700 and 1256×756 logical pixels  
**Input:** Hyprland-injected pointer and keyboard events; no physical input or screen-reader speech test.

## Scope

This was a task-based visual pass of the built-in project, hierarchy and selection, Design/Library switching, a one-hour simulation and Results, followed by loading a temporary routed V3 project and inspecting its saved points and same-route measurement. No source files or tests were changed or run. The binary predates the in-progress Split/Del route editing changes; those controls were not evaluated.

The built-in project completed Run #1 at 3600 s with 3,600 reports. At both sizes, the completed sample, plots, simulation status, and residual card were visible. At 1000×700, the Results down control reached the energy ledger and explicit tolerance section. The residual was −2.97606e−8 J and the default assessment was clearly labeled `NO LIMIT`; no tolerance was applied. See [1000×700 result](results-one-hour-1000x700.png), [1256×756 result](results-one-hour-1256x756.png), and [ledger/tolerance](results-ledger-bottom-1000x700.png).

The Library view showed `Supported built-in models · browse only`, a Battery card labeled `Flat-OCV equivalent circuit`, and `More below · scroll or Tab` at both sizes. This visual pass did not establish physical wheel or trackpad delivery. See [1000×700 Library](library-1000x700.png) and [1256×756 Library](library-1256x756.png).

## Routed project and measurement

No tracked routed-project JSON sample was present, so I generated `/tmp/route.json` from the validated demo configuration using `Project::new_with_geometry`. It was a V3 `lumped_resistive_discharge` document named `Critic route fixture`, with outbound points `(0,0,0)`, `(0,0,2)`, `(1,0,2)` m and return points `(0,0.05,0)`, `(0,0.05,2)`, `(1,0.05,2)` m. Both routes are 3 m. The summary and temporary file hash are retained here; the temporary file and generator were removed after the session.

The Open action loaded the file into the Workbench without overwriting any on-disk user project; no project was saved. Selection of Outbound and Return updated the saved role/point context and viewport marker. The centerline-only/no-component-pose disclosure and target-plane reference scale stayed visible. The route point controls showed P2/3 at `(0,0,2) m` for Outbound and `(0,0.05,2) m` for Return. No route geometry was edited or applied.

Measure from Outbound P1 to P3 displayed a 3D chord of approximately 2.23607 m and a 3 m centerline path at 1000×700. Outbound P2 to P3 displayed 1 m for both values at 1256×756. See [P1→P3 at 1000×700](route-measure-p1-p3-1000x700.png), [P2→P3 at 1256×756](route-measure-p2-p3-1256x756.png), [P2 route point](selected-point-p2-1256x756.png), and [Return selection](return-selected-1256x756.png).

## Finding — P2: keep route measurement visible after shrinking the window

**Reproduction:** with a routed project, open Point controls, select Outbound P2/3, set the measurement target to P3, and activate Measure at 1256×756. The full result card fits in Properties. Shrink the client to 1000×700 and wait for layout to settle. The result card moves below the visible Properties region while the point editor occupies the panel; the saved route and measurement state remain in the Workbench, but their numeric result is no longer visible. Activating Measure again at 1000×700 re-reveals the 1 m chord and 1 m path values.

This is a discoverability/layout issue, not loss or corruption of the result. The pinned Properties scroll arrows remain available. The improvement is to recalculate the result-card reveal after a resize, or otherwise keep the last measurement readable without requiring a second Measure action. The resize must preserve the selected role/point, route geometry, camera, simulation state, and result values; it should not recompute the measurement.

Evidence: [measurement before resize at 1256×756](route-measure-p2-p3-1256x756.png), [Properties after shrinking to 1000×700](resize-hides-measurement-1000x700.png), and [result restored by Measure](remeasure-restores-result-1000x700.png).

**Suggested acceptance check:** measure P2→P3 at both acceptance sizes, resize 1256→1000 and 1000→1256, and confirm the complete source/target, chord, and path remain visible after settling. Confirm resize leaves selection, design revision, camera, simulation/run state, and measurement values unchanged. Include a layout regression and a native Wayland retest.

## Other observations and limitations

No additional actionable issue was reproduced in the tested project, hierarchy, Library, one-hour Results, route-selection, or point-navigation paths. The built-in demo is intentionally not a routed fixture. Physical mouse/trackpad input, physical keyboard use, spoken screen-reader output, and fractional-scale input were outside this pass.

An immediate screenshot taken just after resizing 1256×756 to 1000×700 briefly showed an intermediate stale layout. A fresh client/process check and a settled screenshot showed the application still open at the requested size with the expected layout; this was a capture-timing false alarm, not a finding.

No user project was edited or saved. The one-hour result was in memory only. The routed fixture was temporary and removed. After teardown, the original Ghostty-only workspace 1, HDMI-A-1 scale 1, and cursor position `(158,0)` were restored. Cleanup snapshots are included in this directory.
