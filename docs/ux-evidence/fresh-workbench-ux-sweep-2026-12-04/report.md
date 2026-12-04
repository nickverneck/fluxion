# Fresh Workbench UX sweep — 2026-12-04

## Outcome

No new actionable UI/UX issue was reproduced beyond the open items and recently fixed behaviors reviewed before this pass. The 1000×700 and 1256×756 walkthrough completed without changing or saving the design. Screenshots and AT-SPI snapshots are in [`live/`](live/).

## Workflow exercised

| Area | Observation |
| --- | --- |
| Project and hierarchy (1000×700) | Opened the copied 70-point route fixture. The project name, saved/open status, Design/Library switch, hierarchy, and route selection were inspectable. The hierarchy scroll control exposed Outbound when it was below the compact panel viewport; this matches an existing open hierarchy-overflow item. |
| Library and route inspection | Library opened and showed the supported-model catalog. Selecting Outbound exposed its route summary, inspection action, and point-controls action. Point navigation controls were visible after reveal. No geometry edit was applied. |
| Simulation | Set Run Until to 3 s and completed Run #1. The status reported completion at 3.000 s, with three samples. The UI exposed current, terminal voltage, state of charge, wire temperatures, and a residual of approximately `1.047e−13 J`. |
| Results and energy | Results exposed three chart summaries and an energy ledger with battery chemical-energy decrease, load delivery, wire thermal storage, and residual. The selected final sample remained available after switching back to Viewport. |
| Viewport (1256×756) | Fit scene worked, and Outbound remained selected. The route-only view visibly labels its content “METRIC ROUTE CENTERLINES” and says component poses, terminal locations, and diameter are not shown. |

The results view and the corresponding accessibility snapshots are captured in [`run-complete-1000x700.png`](live/run-complete-1000x700.png), [`results-1256x756.png`](live/results-1256x756.png), and [`viewport-fit-1256x756.png`](live/viewport-fit-1256x756.png). Machine-readable state includes [`run-complete-values-1000x700.json`](live/run-complete-values-1000x700.json), [`results-values-1256x756.json`](live/results-values-1256x756.json), and [`viewport-fit-1256x756.json`](live/viewport-fit-1256x756.json).

## Limits

This was a visual and synthetic AT-SPI walkthrough on native Wayland. It does not establish physical mouse/keyboard usability, screen-reader speech or navigation, high-DPI behavior, or physical accuracy beyond the displayed model outputs. No route coordinate was edited or saved. Existing hierarchy overflow and the previously reviewed Library accessibility activation issue were not filed again.

## Environment and cleanup

Hyprland on Wayland (`xwayland=false`), isolated disposable Workbench on workspace 2, initially 1000×700 and later 1256×756. Ghostty on workspace 1 was left untouched. AT-SPI was temporarily enabled for inspection and restored to disabled; toolkit accessibility remains enabled and screen reader remains disabled. The disposable process was closed without saving. Cursor and active workspace were restored to the recorded baseline. The copied fixture and evidence remain in this directory; temporary root-level fixture aliases were removed.
