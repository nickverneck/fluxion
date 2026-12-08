# Fresh current-density chart Wayland UX critique

## Outcome

The chart renders and behaves as intended at both 1000×700 and 1256×756 on native Hyprland Wayland (`xwayland=false`). A one-hour run retained 3,600 reports. With Outbound at Cu AWG12 and Return at Cu AWG14, the graph showed separate solid/dashed series, a shared 1–3600 s axis, and distinct displayed ranges. The one-hour result reported endpoint averages of 601756.36 A/m² and 956830.09 A/m².

AT-SPI exposes a full-width “Wire current density chart” group and its detail button. The accessible copy identifies `|I| / nominal bare AWG area` as a lumped cross-section average with no spatial field or direction and distinguishes the local infinite-cylinder `Jz` preview. Opening details exposes the retained-sample count, time/Y ranges, min/max envelope behavior, and the same model limits. Sample navigation from report 3600 to 3599 changed the selected sample while all six captured ledger entries stayed identical.

Keyboard traversal through the current-density chart and details works at both sizes. One compact-layout focus-visibility issue is recorded as P2 #58 in [the backlog](../../backlog.md).

## Build and artifact provenance

- Native session: Hyprland 0.57.2, `WAYLAND_DISPLAY=wayland-1`, HDMI-A-1 at 3840×2160, scale 1.
- Build command: `CARGO_TARGET_DIR=/home/nick/dev/fluxion/target/workbench-ui cargo +1.97.1 build --manifest-path prototypes/workbench-ui/Cargo.toml`.
- Rust toolchain: `rustc 1.97.1 (8bab26f4f 2026-07-14)`.
- Process PID 835905 ran `/home/nick/dev/fluxion/target/workbench-ui/debug/electrocad-workbench-prototype`; `/proc/835905/exe` SHA-256 was `2af284a7673736a5808e7cd29c43985b8340dc6686ee5638fa848074f7d42131`.
- The source at initial build was SHA-256 `13d54ce5bd84f92649da15a8e5a35de41af5de1e5cee4b6de18cd140e1c6a671`. The parent made a test-only Clippy/rustfmt cleanup during the run; final source SHA-256 is `175a261d535a9367f1ca32801189ffccf149c7985e91cc1b682ce7bfe21e2bb2`. A final build from that source produced the same executable SHA-256 as the running process. See the individual source/binary hash files in this folder.

This provenance is explicit: build target, process executable path/hash, and final source rebuild are all recorded. The prior chart critique's omission is superseded by the [corrected no-height artifact check](../current-density-chart-corrected-native/native-check.md).

## Layout, data, and accessibility checks

The current-density chart is a separate full-width row after the original three-card row. At 1256×756 its AT-SPI bounds are 712 px wide; at 1000×700 they are 602 px wide. Both screenshots show the two distinct series over the full 1–3600 s duration. The min/max envelope is described as an envelope of actual report samples; all 3,600 reports remain available for sample inspection.

Forward Tab traversal matched this order at both sizes: Next sample, Current chart, Terminal/load chart, Wire temp chart, Wire current density chart, the four chart-detail buttons, exact sample details, then the energy unit selector. Reverse Shift+Tab at 1000×700 returned through density details, wire-temperature details, terminal/load details, current details, density chart, then temperature chart. The density chart group receives a visible focus outline.

At 1256×756 the density disclosure and its focus ring fit fully above the fixed Reduced-Order banner. At 1000×700, the focused disclosure bounds are y=471–502 while the banner begins at y=487, so it covers the lower 15 px of the control/focus outline. The following focused “Show exact sample values” control has bounds y=890–921, outside the 700 px screenshot. At 1256×756, that sample-details focus stop is also below the viewport at y=871–902. The controls remain present in AT-SPI and keyboard traversal advances, but focus does not reveal these later disclosure controls into view.

**Recommended follow-up (tracked as P2 #58):** when Tab or Shift+Tab focuses a chart or sample disclosure in Results, scroll enough to keep its full bounds and focus outline above the fixed caveat/simulation bars. Add TestPlatform coverage for focused bounds at both window sizes, plus native Wayland checks with the density details open. Keep the selected sample, project, and energy ledger unchanged.

## Evidence

- [One-hour completed wide view](hour-run-complete-1256x756.png), [wide density row](density-row-visible-1256x756.png), [wide details open](density-details-open-1256x756.png), and [compact focused density chart](tab-5-1000x700.png).
- Forward Tab snapshots: [1000×700](focus-traversal-1000x700.json) and [1256×756](focus-traversal-1256x756.json). Reverse Shift+Tab: [1000×700](shift-focus-traversal-1000x700.json).
- Accessible chart details and exact selected values: [wide details tree](density-details-open-1256x756.json). Ledger comparison: [sample navigation invariance](ledger-invariance.json).
- [Desktop and accessibility restoration check](restoration-check.json).

The unsaved in-memory AWG14 edit was discarded when the app closed; no project was saved. AT-SPI and GNOME toolkit accessibility were restored to their initial `false` values. Workspace 4, cursor `(3839,1080)`, monitor geometry, and the existing Ghostty/Chrome client identities were restored. This critique used AT-SPI actions and synthetic Hyprland input, not physical hardware or spoken Orca output.
