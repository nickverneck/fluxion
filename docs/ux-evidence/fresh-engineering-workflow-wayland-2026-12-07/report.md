# Fresh Engineering Workflow UX Review — 2026-12-07

## Setup

Reviewed current `HEAD` (`2fba3ed Add arbitrary-axis conductor sampling`) on Hyprland, native Wayland, 3840×2160 at scale 1. Hyprland reported the workbench as `xwayland=false`. The pre-existing desktop had Ghostty tiled on workspace 1; the workbench was launched with `./prototypes/workbench-ui/run.sh`, inspected at 1000×700 and 1256×756, then closed without saving. No project file was changed.

AT-SPI was temporarily enabled for this review. The screen-reader preference remained false. The review used AccessKit actions for component and material selection, plus Hyprland-generated Tab key events. Physical keyboard/mouse input and spoken Orca output were not tested. Accessibility settings and the original desktop layout were restored after closing the app.

## Walkthrough

1. Inspected the initial Design view, selected Battery inspector, illustrative viewport and compact layout at both target sizes. The viewport explicitly labels itself “NOT TO SCALE · NO FIELD DATA”; the UI identifies the physics as reduced-order and approximate.
2. Selected Outbound wire. At 1000×700, the right Properties panel showed its selected role, copper material profile, AWG-derived bare-conductor diameter/area and scroll controls. The available Aluminum option, conductor-size input and its accessible validation description were present in the tree.
3. Activated **Run 1 hour** with Outbound selected. The run completed at 3600 s with 3600 reports in approximately 1.38 s of wall time. Results selected sample 3600 and exposed the three actual-report chart summaries, energy-display unit radios, final values and residual. The final values were 1.992 A, 47.841 V, 90.04% SOC, 25.33 °C on each wire, and −2.976060×10⁻⁸ J residual with tolerance unset. These are observations from the prototype, not independent validation of physical accuracy.
4. Inspected Results at 1000×700 and 1256×756. At each size, the sample header, Previous/Next, J/Wh/kWh controls, three plots and final metric cards remained available; the header points users to the ledger/tolerance content below. The viewport and inspector remained separate from the central Results view.
5. Selected Aluminum for Outbound from the Library/inspector. The previous run was invalidated, the displayed result metrics returned to unavailable, the project changed to `UNSAVED CHANGES`, and status stated `Outbound wire updated · next run starts at t = 0 s`. This preserves the important separation between a changed design and stale results.
6. On a fresh launch at 1256×756, initial focus was the Battery tree item. One Tab moved to Outbound, then Return, Load, and the Properties scroll control. Focus names and roles were read from the live AT-SPI tree after each generated key.

## Findings

No new blocking UX or accessibility issue was reproduced in this workflow. The existing **P2 #52 Results End destination** concern is already addressed by the current implementation and the fresh [Results scroll refresh review](../results-scroll-refresh-wayland-review-2026-12-07/report.md): one End press at both sizes reveals the first ledger entry and updates the position indicator; Ledger and Tolerance actions expose their respective sections. I did not reopen or duplicate it.

The compact view keeps editable model controls reachable through Properties scrolling, and the visible model-limit labels distinguish the illustrative viewport from field data. Changing material clears the completed result and marks the project unsaved. No new backlog task is proposed from this pass.

## Evidence

- [Initial Design, 1000×700](screenshots/design-initial-1000x700.png)
- [Initial Design, 1256×756](screenshots/design-initial-1256x756.png)
- [Outbound properties, 1000×700](screenshots/outbound-properties-1000x700.png)
- [One-hour Results, 1000×700](screenshots/results-1000x700.png)
- [One-hour Results, 1256×756](screenshots/results-1256x756.png)
- [Aluminum change and result invalidation, 1256×756](screenshots/aluminum-change-invalidates-results-1256x756.png)
- [One-hour run accessibility summary](one-hour-run-accessibility-summary.json)
- [SHA-256 checksums](sha256.txt)

## Limits and cleanup

All input was generated through AT-SPI actions or Hyprland key injection. Physical input, Orca speech, X11, high-DPI scaling, and a project save/reopen cycle were not exercised. The run values above were not used as evidence of numerical correctness.

The workbench was closed without saving. Workspace 1 returned to only the original Ghostty window at `(22,22)`, size 3796×2116. `toolkit-accessibility`, `screen-reader-enabled`, and AT-SPI `IsEnabled` were restored to false.
