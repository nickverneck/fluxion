# Fresh workbench UX audit

## Environment and setup

Reviewed commit `8122f96` on native Hyprland Wayland (`xwayland=false`), 3840×2160 output at scale 1. The workbench client was tested at exactly 1000×700 and 1256×756.

The built-in 70-point routed V3 project was copied to `/tmp/electrocad-fresh-audit/electrocad.json` and opened as a disposable fixture. No Save action or design edit was made. Input used a Wayland virtual pointer and `wtype` keyboard events.

## Workflows exercised

- **Project Open and state:** Expanded Path, entered the disposable absolute path, and activated Open. At 1000×700, the app reported `SAVED PROJECT` and `Opened electrocad.json`; the routed centerline and target-plane ruler appeared, with simulation at t=0 and blank result metrics. A long Name value horizontally scrolls with the caret; Home showed its beginning. At 1256×756 the full project name appeared in the title while the editable field remained width-limited. This was normal editable-field scrolling, not a defect.
- **Hierarchy and routed inspector:** Used the pinned hierarchy Up control to reveal Outbound, then selected it. The row selection, route marker, and pinned inspector agreed on saved Outbound P1/70. The project remained saved.
- **Measurement:** Entered target 70 and activated Measure with Enter. This fixture displayed a 17.26379 m 3D chord and 17.93937 m centerline path. The saved route, camera, simulation, and results did not change.
- **Simulation and plots:** Run 1 hour completed in about two seconds with Run #1, 3600 retained reports, and a final time of 3600 s. The status cards showed 4.714 A, 47.623 V, 76.43% SOC, 26.84/26.84 °C, and a 1.922e−9 J raw residual. Current, terminal/load voltage, and outbound/return temperature plots were visible. No tolerance was applied, and the UI retained `NO LIMIT`.
- **Results scrolling:** At 1000×700, virtual-wheel input over the Results pane moved its content without zooming the viewport or changing simulation values. After about 28 notches (roughly 80 px of content movement), the energy-ledger heading and boundary copy were visible; after about 38 notches, the first ledger value began to enter view. The `scroll for ledger/tolerance` prompt belongs to the scrolling content and disappears after the first movement. The Viewport/Results tabs remain pinned, but no persistent scroll thumb or Results Up/Down control was visible. At 1256×756, with the same scroll position, the ledger explanation and first two rows were visible.
- **Library and responsive layout:** Library remained selectable and showed the built-in Battery model labeled `Flat-OCV equivalent circuit` under `Supported built-in models · browse only`. At 1256×756 the Library card, Results pane, pinned Properties context/measurement, and simulation status remained separated without overlap.

## Finding and follow-up

The Results pane is scrollable with a wheel, but its only visible continuation cue scrolls away. At the compact size, several more wheel notches were required before the first energy value appeared, and the tolerance panel remained farther down. A focused follow-up task is recorded as P2 #20: keep Results continuation/position discoverable and verify keyboard-only access to ledger and tolerance controls at both window sizes.

## What was not verified

This was a bounded walkthrough, not a repeat of the historical regression suite. I did not activate Fit scene or Focus point, edit a route coordinate, activate the energy-tolerance fields, scroll through the remaining Library profiles, test a screen reader, or use a physical wheel/trackpad. The route measurement was activated by keyboard, but this did not establish a full keyboard-only end-to-end engineering workflow. Existing focused Wayland reviews cover many of those interactions; see P1 #11 and the route measurement evidence.

## Screenshots

- [Compact new-project baseline](compact-new-project-1000x700.png)
- [Compact Name caret at beginning](compact-name-field-home-1000x700.png)
- [Compact Outbound selection](compact-outbound-selected-1000x700.png)
- [Compact route measurement](compact-route-measurement-1000x700.png)
- [Compact one-hour completion](compact-run-complete-1000x700.png)
- [Compact Results after scrolling](compact-results-ledger-after-scroll-1000x700.png)
- [Wide Library and Results](wide-library-results-1256x756.png)
