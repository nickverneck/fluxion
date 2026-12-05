# Fresh ElectroCAD workbench UX review — native Wayland

Date: 2026-12-04  
Compositor: Hyprland 0.57.2  
Display: HDMI-A-1, 3840×2160, scale 1  
Application: ElectroCAD GPUI + direct-wgpu workbench prototype, native Wayland (`xwayland=false`)  
Client sizes: 1000×700 and 1256×756

## Walkthrough

Launched the workbench, inspected the initial design and inspector, ran the built-in one-hour discharge, opened Results, and navigated to the ledger/tolerance section. The one-hour simulation reached 3600 s and displayed three actual-sample charts with current, terminal/load voltage, and separate outbound/return wire temperature legends. Results retained the run while changing the selected design role. The visible energy assessment clearly said `NO LIMIT`, showed blank optional tolerances, and stated that no pass/fail limit was applied; its copy also limits what the residual means. The top-level warning says the scene preview is not to scale, and the workbench visibly identifies the reduced-order model and approximate material profiles.

At 1000×700, Project, Design/Library, hierarchy, viewport tabs, simulation controls, summary cards, and Properties stayed within the client. The inspector and hierarchy require scrolling at this size, with explicit bounded arrows in their headers. The Library’s first card continues below the visible content region, so it requires scrolling; this matches existing library behavior documented elsewhere. The project-name excerpt at this size is visibly ellipsized; its inspection/edit behavior is already tracked and was not reassessed here.

## New actionable UX task

### P2 — label the two per-conductor dashboard temperatures

**Reproduction:** select Return wire, set its Initial temperature to 35 °C, Apply, then Single Step. At 1 s the dashboard shows `LATEST WIRE TEMP 25.00 / 34.95 °C`. Repeat at 1256×756; the same two unlabeled values appear. Captures: [1000×700](unequal-wire-temperatures-1000x700.png) and [1256×756](unequal-wire-temperatures-1256x756.png). The test was in-memory only and no project was saved.

**Impact:** the editable model allows the two conductors to have different material and initial-temperature inputs, and the Results plot names Outbound and Return. The compact dashboard tile does not say which displayed temperature belongs to which role. A user comparing the dashboard with the hierarchy, inspector, or plots must infer the ordering. Equal default temperatures hide the ambiguity.

**Recommended fix:** give each number a visible and accessible role label, for example `Out 25.00 °C` and `Return 34.95 °C`, or split the tile into two compact labeled values. Keep the ordering consistent with the Results legend.

**Acceptance checks:** test unequal temperatures in both directions (Outbound hotter and Return hotter) at 1000×700 and 1256×756; confirm the role remains clear after selection changes, a new run, a paused/canceled snapshot, and Results sample navigation; verify the dashboard’s accessible name includes both role/value/unit pairs; ensure no overlap or truncation.

## Existing open checks / limits of this review

- Pointer input was Hyprland synthetic input, not physical input. This review does not close physical-pointer, high-DPI, or P1 viewport-overlay validation.
- AT-SPI and Orca were not enabled for this pass; accessible names, spoken output, and text-entry behavior were not tested.
- No project was saved and no project replacement, file picker, invalid-edit, routed-project, metric-ruler, or error-overlay workflow was tested.
- The walkthrough does not validate physics accuracy; it only observed UI values and labels from the current reduced-order workbench.

Evidence and exact steps are in [input-log.md](input-log.md).
