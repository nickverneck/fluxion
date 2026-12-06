# Fresh native Wayland Workbench UX critic — round 52

**Tested:** 2026-12-05 (America/New_York)  
**Revision:** `20345408cc2f14b0308f843d26080cbd1c4cc9ca` (`2034540`)  
**Result:** No new actionable UX defect reproduced. No backlog item was added. The prior round-51 report remains unchanged; this report covers the current magnetic-probe UI.

## Setup

Launched with the documented `./prototypes/workbench-ui/run.sh` path and Rust 1.97.1. Cargo ran `target/workbench-ui/debug/electrocad-workbench-prototype`; its SHA-256 is `86527bf366afce5576c221aeabbcfa72bc0b52087b5d2f73f174f5c9a43ef5a0`. The recorded source, manifest, and lockfile hashes match `git show HEAD:<path>` for the tested revision; details are in [launch identity](launch-identity.txt).

Hyprland 0.57.2 on HDMI-A-1 (3840×2160, scale 1) reported a native Wayland client (`xwayland=false`). The main walkthrough used a floating 1000×700 client at `(100,100)`; the Results/probe layout was also inspected at 1256×756. Input used AT-SPI actions plus compositor-injected pointer and key events. The AT-SPI tree was inspected with the screen-reader preference off; no audible speech or physical input was tested.

## Walkthrough

### Project state, hierarchy, and viewport

On the default `48 V discharge bench`, editing the Project name to `Round52 dirty state` showed `UNSAVED CHANGES`. I entered `/tmp/electrocad-magnetic-probe-review/electrocad.json` in the revealed path field and pressed Return. **Keep editing** retained the name and showed `Open canceled · current design preserved`; repeating the open and choosing **Replace project** loaded the routed fixture and updated the window title. The fixture hash remained `6031bb648f0e05454fccdb4dc1083a1946d8aea6a78ecb63dd8a739b050477f3`. No project was saved.

Selecting Outbound in the Design hierarchy changed the inspector to Outbound wire. A pointer click on the default Battery mesh selected Battery. I opened View controls, snapped to +X, and reset; on the routed fixture I snapped to +Y and clicked a route centerline. The hierarchy and inspector selected **Outbound wire · P1/2**. The route-only viewport badge and 1 m reference scale were readable. Returning to Results preserved Run #1 and the selected report.

### Simulation, Results, and energy units

I set the absolute target to 5 s and used **Run Until**. The run completed at 5.000 s with five retained reports; Results showed sample 5/5. Previous and Next moved 5→4→5. The current Results controls exposed **J**, **Wh**, and **kWh**. Selecting Wh and kWh converted the ledger while retaining exact joule equivalents; for example, battery chemical decrease displayed as `0.13277318148014416 Wh` and `0.00013277318148014418 kWh`, both equivalent to `477.98345332851903 J`. The ledger names joules as the stored unit. This confirms the already-closed [backlog item 33](../../backlog.md#p2--workbench-ux), rather than reopening the earlier round-51 finding.

### Results magnetic probe

At 1000×700, three activations of the pinned Results-down button exposed the complete probe card. At 1256×756, the probe card and the start of the energy ledger were visible in the same Results view. Before route directions were chosen, the card said `Choose Along or Against for both routes; current direction is not inferred.` The X/Y/Z entries showed meters, direction controls were named radio buttons in AT-SPI, and the card stated that it uses the selected report current as steady at the report endpoint, ideal zero-radius filaments in vacuum, no inferred terminal connectivity, and no induction/transient Maxwell solution.

With Outbound **Along** and Return **Against**, sample 5 at `(0,0,0) m` showed `Bx=0 T`, `By=1.5912903e-5 T`, `Bz=0 T`, and `|B|=1.5912903e-5 T`. Editing X to `0.01 m` updated `By` and `|B|` to `1.6576773e-5 T`. The displayed Against descriptions correctly said current opposes the saved vertex order. No placeholder zero appeared while direction was missing.

## Findings and evidence

No new open task was warranted. The probe, dirty-open decision, selection, result navigation, and energy conversions behaved as expected in the covered paths. This pass did not repeat file-save writing, invalid-file opens, Pause/Resume, screen-reader speech, physical input, high-DPI scaling, or independent field-equation validation.

Key captures and AT-SPI snapshots: [initial view](initial-view-1000x700.png), [dirty-open confirmation](dirty-open-confirmation-1000x700.png), [kept design](dirty-open-kept-1000x700.png), [routed project](project-replaced-with-routed-fixture-1000x700.png), [5 s Results](run-complete-1000x700.png), [sampled probe](probe-sampled-field-1000x700.png), [changed X probe](probe-x-0-01m-1000x700.png), [routed centerline pick](routed-centerline-picked-1000x700.png), and [Results/probe at 1256×756](results-probe-1256x756.png). Matching JSON trees and the input log are in this directory.

## Cleanup

The review Workbench was closed. The original Ghostty client, monitor JSON, workspace JSON, and cursor position `(600,265)` match baseline. Toolkit accessibility, screen-reader preference, and AT-SPI `IsEnabled` are false after cleanup. The fixture remains unchanged. See [cleanup validation](cleanup-validation.txt). `SHA256SUMS` covers every regular file in this directory except the manifest itself.
