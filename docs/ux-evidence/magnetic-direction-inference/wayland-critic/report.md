# Fresh native Wayland critic — magnetic direction inference

**Date:** 2026-12-07 (America/New_York)

**Environment:** Hyprland 0.57.2, native Wayland (`xwayland=false`), HDMI-A-1 3840×2160 at 30 Hz, scale 1, RTX 3080.

**Result:** Automatic direction inference, override/reset, and incomplete-topology fallback worked. The fresh pass found one actionable layout defect: direction provenance text overlaps the Along/Against controls and pushes Return controls outside the Results viewport at both tested sizes. See [P2 backlog item 50](../../../backlog.md).

## Setup and method

The original desktop had one Ghostty client on workspace 1. Before GUI actions, I saved client, workspace, monitor, cursor, accessibility, Hyprland version, and configuration-hash snapshots in [`before.json`](before.json). The Workbench was built with:

```text
CARGO_TARGET_DIR=target/workbench-ui cargo +1.97.1 build --manifest-path prototypes/workbench-ui/Cargo.toml
```

The build succeeded. It ran as a temporary floating native Wayland client on workspace 3, with `DISPLAY` removed from the child environment. AT-SPI and toolkit accessibility were enabled temporarily; the screen-reader preference stayed off.

The build used repository HEAD `2b47c01aee9c2dbaa19ced8afcdf11bbfe6803cf`; source and binary checksums are recorded in [`build-inputs.txt`](build-inputs.txt). The [`complete-fixture-v5.json`](complete-fixture-v5.json) and [`incomplete-fixture-v5.json`](incomplete-fixture-v5.json) fixtures are disposable copies. The complete fixture declares Outbound Start → Battery positive, Outbound End → Load A, Return Start → Battery negative, and Return End → Load B. This should infer Outbound Along and Return Against from the saved vertex ordering. The incomplete copy omits the Return End association. Neither source fixture nor application project was saved or edited.

Hyprland virtual keyboard events and AT-SPI actions were used; no physical input device or audible screen reader was used.

## Complete topology, preview, and overrides

At 1000×700, the Workbench opened the complete project, ran to 5 s, and exposed the magnetic probe in Results. AT-SPI showed the selected `Outbound conventional current follows stored vertices` and `Return conventional current opposes stored vertex order` radio options. The group labels identified the values as “inferred from declared attachments.” At probe `(0.5, 0.025, 1.0) m`, the UI reported a finite field of approximately `Bx = −7.1026797e−8 T`, `By = 0 T`, `Bz = 8.8949861e−9 T`, and `|B| = 7.1581608e−8 T`. These are live UI observations, not independent physics validation. See [`complete-inferred-field-1000.png`](complete-inferred-field-1000.png) and the matching [AT-SPI snapshot](complete-inferred-field-1000.json).

Manually selecting Outbound Against and Return Along changed both provenance labels to “manual override” and exposed the `Use inferred directions` button. At 1000×700, Tab from the Return selection focused the reset button, and Space restored the inferred selections. At 1256×756, the button’s AT-SPI Click action also restored inferred selections. The button disappeared after reset. The group selection and provenance states are captured in [`manual-override-1000.json`](manual-override-1000.json), [`reset-button-key-focused-1000.json`](reset-button-key-focused-1000.json), [`inferred-after-key-reset-1000.json`](inferred-after-key-reset-1000.json), [`manual-override-1256.json`](manual-override-1256.json), and [`inferred-after-a11y-reset-1256.json`](inferred-after-a11y-reset-1256.json).

## Reproduced layout defect

With inferred provenance at 1000×700, the visible copy `inferred from declared attachments` occupies enough width to overlap the radio options and the neighboring route group. Client-local AT-SPI bounds from [`complete-inferred-field-1000.json`](complete-inferred-field-1000.json) show:

- Outbound group `[185, 316, 288, 29]`; its Against option `[513, 316, 61, 29]` falls inside the Return group’s horizontal span.
- Return group `[481, 316, 288, 29]`; its Against option `[790, 316, 61, 29]` extends beyond the Results viewport’s right edge at x=778.

At 1256×756, the same issue remains: the Outbound group is `[253, 270, 343, 29]`, the Return group begins at x=604, and the Outbound Against option `[581, 270, 61, 29]` intrudes into the Return group. The Return Against option `[913, 270, 61, 29]` extends beyond the Results right edge at x=956. The screenshots show visible text and controls drawn across each other or clipped: [`complete-inferred-field-1000.png`](complete-inferred-field-1000.png) and [`inferred-1256.png`](inferred-1256.png).

The unavailable-provenance copy also overlaps at both sizes; [`incomplete-run-complete-1256.png`](incomplete-run-complete-1256.png) shows the same compact row before manual selection. Short “manual override” provenance fits without the collision. The issue affects the primary Along/Against controls whenever inference is active or unavailable and is tracked in P2 #50.

## Replacement and incomplete-topology fallback

Before replacement, both route directions were manually overridden. Opening the three-attachment fixture replaced the project and cleared the overrides. The new run showed no inferred selection, labeled each group “unavailable; choose manually,” displayed “Complete declared battery and load terminal attachments or choose Along or Against for both routes,” and did not expose a reset-to-inference action. The run completed at 3600 s with 3600 retained reports; clicking the manual options remained available and changed each group’s provenance to “manual override.” The 1256×756 incomplete fallback is captured in [`incomplete-project-open-1256.png`](incomplete-project-open-1256.png), [`incomplete-run-complete-1256.png`](incomplete-run-complete-1256.png), and [`incomplete-manual-available-1256.png`](incomplete-manual-available-1256.png). The compact manual state is in [`incomplete-manual-1000.png`](incomplete-manual-1000.png).

The probe remains labeled as an analytical, steady-current vacuum filament preview. The interface says declared attachments do not establish physical contact and this is not an induction or transient Maxwell solution. No error-free UI observation is treated as validation of the field calculation.

## Cleanup and limits

The Hyprland Lua `closewindow` helper was unavailable, so the cleanup script used its isolated Workbench-PID SIGTERM fallback; the temporary portal window also closed. The temporary Hyprland rule was disabled, the active workspace and cursor were restored, and toolkit accessibility, screen-reader preference, and AT-SPI state were reset. [`cleanup-validation.txt`](cleanup-validation.txt) records exact before/after equality for session variables, monitor state, workspace topology, clients, cursor, accessibility states, Hyprland version, and Hyprland configuration SHA-256. Only the original Ghostty client remained after cleanup.

Physical keyboard/mouse, Orca speech, high-DPI displays, and other window sizes were not tested. No user project was opened or changed.
