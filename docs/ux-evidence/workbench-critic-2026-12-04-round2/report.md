# Independent Workbench UX Critique — Round 2

Date: 2026-12-04  
Commit reviewed: `d0e35a7` (`Label dashboard conductor temperatures`)  
Platform: Hyprland 0.57.2, native Wayland (`xwayland=false`), 3840×2160 output at scale 1, RTX 3080  
Workbench client size: 1256×756 logical pixels

## Summary

No new actionable UX, accessibility, or scientific-clarity finding was reproduced in this pass. At 1256×756, lower hierarchy roles require scrolling; this is the expected overflowing hierarchy view with bounded controls and the pinned Battery action already present. The separate real-device wheel/trackpad delivery check remains open under P2 #8. Unrelated file types in Open remain tracked by the open-file-filtering backlog item. I did not file these existing behaviors again.

## Walkthrough and observations

- **Project and Design:** Launched `./prototypes/workbench-ui/run.sh` from the repository at HEAD. The built-in `48 V discharge bench` opens as `NEW PROJECT`; the header distinguishes that state from a saved project. Design exposes project naming and Save, Save As, Open, and New actions. The initial view labels the central content `Circuit layout`, while the viewport overlay identifies it as a not-to-scale 3D preview with no field data and the header calls it illustrative. This wording set did not create a reproduced claim that field results were present. See [initial design](initial-design.png).
- **Library:** Selecting Library showed supported built-in model cards and the `browse only` scope. No separate project objects or unsupported physical behavior were implied by the card text. See [library](library.png).
- **Viewport and camera:** The collapsed `View controls` button expanded to an axis legend and six signed snap views. Selecting −Z changed the view while retaining Outbound wire selection and the completed run. The overlay remained inside the viewport. See [−Z camera snap](camera-snap-minus-z.png).
- **Wire properties:** Selecting Outbound wire showed its saved material, AWG size, conductor length, initial temperature, shared ambient temperature, and shared convection coefficient. The scroll controls revealed lower parameters and the explicit `No saved conductor route. Open a V2 project to edit SI route points.` state. The narrow Design hierarchy did not show all four roles at once at this client size; this is the already-open hierarchy item. No geometry or property was edited. See [wire properties](wire-properties.png).
- **Simulation and Results:** Clicking `Run 1 hour` completed at 3600 s. Results exposed Current, Terminal/load, and Wire temp charts with labeled series, sample range, time range, Previous/Next navigation, and `Show details`. Wire temperature legends identify Outbound and Return. The final dashboard separately labels both wire temperatures. See [one-hour Results](results-one-hour.png).
- **Energy messaging:** Results navigation exposed the residual explanation and tolerance assessment. The residual text describes the signed balance and explicitly says it is numerical imbalance, not a physical energy transfer. The default tolerance state reads `NO LIMIT` and explains that no pass/fail limit was applied. The fixed simulation summary describes the energy boundary and signed convection convention. See [energy ledger](energy-ledger.png).

## Candidate findings

None beyond the already-tracked P2 items above. The walkthrough does not establish numerical/physical validity; the displayed residual and model values were inspected only as UI content. No material or geometry edits were applied, and no project file was saved.

## Method and limits

Pointer activation used a temporary virtual uinput mouse on the native Wayland session. This confirms compositor-delivered application pointer events, but does not substitute for a physical mouse or trackpad. I did not validate spoken screen-reader output or high-DPI scaling. I did not use the Open dialog because its current file filtering is already tracked. The short run created session results only; I exited the app without saving.

All screenshots are 1256×756 crops of the native workbench client. SHA-256:

| Capture | SHA-256 |
|---|---|
| `initial-design.png` | `812c063689b24154921c95c21c7021e960f10cedca174685af39dbdb728c3902` |
| `library.png` | `030b59a8abb130047aa6e163afb30bcbdb579bc8e0f0f25424808705c5d7dfde` |
| `camera-snap-minus-z.png` | `a47f909596e90f81e45339c73f1737ea80a83f04d57e32a9604c775cf7d3fdb3` |
| `results-one-hour.png` | `3cf683dffc52bd9ea8481f8c5c5d7ccbac667a004a8a988fa5665f32ba7c2846` |
| `energy-ledger.png` | `d37c75184d1dab6b2dc7504e23cd1565f81aa4ac85c3b487ca0ad7e753840e24` |
| `wire-properties.png` | `7f1e0100e71b9812379d3c1080f4d7edcf2739ce35062263e0a14fcf94608634` |
