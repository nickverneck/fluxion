# Wayland UX evidence: terminal marker picking

Date: 2026-12-09. The native Workbench ran on Hyprland/Wayland at logical client sizes **1000×700** and **1256×756** (`xwayland=false`). The debug binary SHA-256 was `8367348ed36b86defb6662a531fd8161c00a57c60e6524c453c28cbfc83c76c2`.

All projects were disposable V5 fixtures under `/tmp/electrocad-terminal-marker-wayland/`. No Save/Save As action was used and no user project was opened. Pointer clicks were injected through Hyprland/evdev UInput; AT-SPI was used to activate controls and inspect selection, focus, and extents. These are synthetic compositor inputs, not physical mouse/keyboard input. `input-log.jsonl` contains the action log; tree snapshots and screenshots are retained alongside this report.

## Four direct picks

The anchor-only fixture has four distinct SI terminal locations and no routed geometry, so each terminal marker is independently visible. A post-run +Y camera view kept all markers clear of the viewport notice.

| Terminal | SI location (m) | 1000×700 marker center | 1256×756 marker center | Result |
|---|---:|---:|---:|---|
| BatteryPositive | (-1.25, 0.90, 0.15) | (333, 319) | (435, 347) | Battery selected; BatteryPositive X editor focused |
| BatteryNegative | (-1.25, -0.45, -0.10) | (370, 297) | (478, 320) | Battery selected; BatteryNegative X editor focused |
| LoadA | (1.40, 0.75, 0.35) | (614, 338) | (758, 370) | Load selected; LoadA X editor focused |
| LoadB | (1.40, -0.80, -0.25) | (575, 285) | (715, 308) | Load selected; LoadB X editor focused |

Each click was checked against a fresh AT-SPI snapshot. At 1000×700 the focused X entry was fully visible at x=802, y=405; at 1256×756 it was at x=982, y=457. The associated terminal editor controls fit in the inspector. Pixel comparison of the viewport crop before and after each pick found **zero changed pixels** at both sizes, so marker selection did not move the camera. Evidence: [1000×700 baseline](after-run-plus-y-collapsed.png), [1000×700 BatteryPositive](anchor-after-positive-plus-y-1000x700.png), [BatteryNegative](anchor-after-negative-plus-y-1000x700.png), [LoadA](anchor-after-load-a-plus-y-1000x700.png), [LoadB](anchor-after-load-b-plus-y-1000x700.png); [1256×756 baseline](anchor-after-run-plus-y-1256x756.png), [BatteryPositive](anchor-1256-positive.png), [BatteryNegative](anchor-1256-negative.png), [LoadA](anchor-1256-load-a.png), [LoadB](anchor-1256-load-b.png). Matching JSON snapshots record selected hierarchy rows and focused field names.

The fixture SHA-256 was `9936c2ad5b99d2667c73a4d7a98c0d35657a79ea5beaf4af4c6f21a6b5249ba7`. Its SI values remained unchanged; no save was performed.

## Run and miss behavior

`Run 1 hour` completed in simulation time `3600.000 s` without waiting an hour. Before and after the four picks, the run remained complete and the ledger entries matched exactly:

- Battery chemical decrease: 344147.72773962107 J
- Battery internal-resistance heat: 1142.338527279642 J
- Load energy: 342701.5581839193 J
- Wire stored heat, aggregate: 14.827233644932315 J
- Net wire-to-ambient convection, aggregate: 289.0037948069944 J
- Numerical residual: -2.976059931825148e-8 J

The status remained 1.992 A, 47.841 V, 90.04% SOC, and 25.33 °C for both wires. The baseline and post-pick ledger snapshots are [here](anchor-only-run-tree-1000x700.json) and [here](anchor-results-after-picks-1000x700.json); the latter’s screenshot is [here](anchor-results-after-picks-1000x700.png).

Blank-canvas clicks at (730, 400) and (900, 450) at the two sizes did not pick another component: the selected Load row remained selected and the terminal editor closed. Evidence: [1000×700 snapshot](anchor-after-blank-miss-1000x700.json) and [1256×756 snapshot](anchor-1256-blank-miss.json).

## Viewport notice and route overlap

After a run, `Magnetic probe · NO GLYPH` appears as static text with no AT-SPI action or visible dismiss control. In the +Z view it visually covered BatteryPositive. A pointer click at the estimated obscured BatteryPositive center (468, 246) still selected Battery and focused BatteryPositive, so the notice obscures the glyph but **does not intercept the pick**. Switching to +Y reveals all four markers without moving or editing the design. The notice has no independent reposition/dismiss control. Evidence: [+Z with notice](warning-plus-z-1256.png), [click-through result and accessibility tree](warning-click-estimated-battery-positive.png).

A routed V5 fixture was also opened for the draft-guard probe. Its route lines did not coincide with terminal markers; no artificial route/marker overlap or ambiguous-hit precedence case was created. This remains unverified.

## Draft guard walkthrough

Both dirty-draft flows were reached through the ordinary UI. No project data was applied or saved.

- **Terminal editor:** changed BatteryPositive X text from -1.25 to -1.24, then clicked LoadB. A visible message said “Apply or cancel this terminal-location draft before changing the selected component.” Battery remained selected. `Cancel editing Battery terminal positive location` restored the draft; the next LoadB pick selected Load and opened LoadB. The temporary text was discarded. At 1256×756 the Apply/Cancel row initially sat partly below the inspector viewport; `Scroll Properties downward` exposed the complete row. Evidence: [blocked selection](dirty-terminal-switch-1256.png), [actions after inspector scroll](dirty-terminal-properties-scrolled-1256.png), [resolved selection](after-draft-cancel-select-load-1256.png).
- **Outbound route point:** changed the text for P1 X from 0.0 to 0.01 without applying. The UI labeled it an unapplied route-coordinate draft and stated saved geometry/results remain unchanged until Apply. Clicking BatteryPositive left Outbound selected and presented “Unapplied route-coordinate draft. Confirm to discard it and continue to Battery; Keep editing preserves these values.” The buttons were `Discard route-coordinate draft and continue` and `Keep editing route-coordinate draft`. Discarding continued to Battery and cleared the draft. Therefore the combined Battery-selected/dirty-Outbound state is **not reachable through this UI path**: the route guard blocks the selection change until the user chooses. Evidence: [dirty draft](dirty-outbound-route-draft-1256.png), [confirmation](dirty-route-attempt-battery-pick-1256.png), [discard and continue](dirty-route-discard-to-battery-1256.png).

**Follow-up candidate (P2):** auto-scroll or pin the terminal draft’s Apply/Cancel controls into view when the guard blocks a selection change at 1256×756. The existing scroll control works, but the choice is initially below the inspector viewport.

## Limitations and cleanup

The walkthrough used synthetic compositor input and AT-SPI; it did not use a physical mouse or Orca. Route overlap precedence was not tested. The two fixture hashes and retained binary hash are listed in `fixture-hashes.txt`; `SHA256SUMS` covers the retained evidence files. Temporary fixtures and processes were removed after the walkthrough; desktop/accessibility state was restored and recorded in `environment-after.json`.
