# Workbench UX review: round 10

## Scope and setup

Freshly rebuilt the current UI source using Rust 1.97.1:

```sh
CARGO_TARGET_DIR=/home/nick/dev/fluxion/target/workbench-ui \
TMPDIR=/home/nick/dev/fluxion/target/workbench-ui/tmp \
CARGO_BUILD_JOBS=1 cargo +1.97.1 build \
  --manifest-path prototypes/workbench-ui/Cargo.toml
```

Build completed successfully. Ran the app under managed i3 on Xvfb `:102` at 1600×1000×24. This was an X11 virtual display, not a native Wayland session. i3 tree geometry confirmed the requested **client** sizes exactly. For this floating-window config, the corresponding i3 resize sizes were 1004×720, 1004×776, 1260×720, and 1260×776 (frame/title included).

## Results

**Pass: fresh no-results state at all four client sizes.** The first fresh launch was captured at 1000×700, then resized through 1000×756, 1256×700, and 1256×756. A second fresh launch was also captured at 1256×756. In each state the footer retained Simulation/status, Run 1 hour, target-time input, Run Until, Pause, Resume, Single Step, Cancel, and all five metric tiles. At compact sizes, the compact boundary summary and `Residual tolerance: NO LIMIT` wrap within the footer. At wide sizes, the full energy-boundary definition and tolerance wrap without hiding the status row or controls. No footer text or tiles overlap or clip.

**Pass: selection redraw.** Sent Down from the fresh Battery selection; the hierarchy highlight, property inspector (Outbound wire), and viewport updated at 1256×756. The footer remained present.

**Pass: resize-only in both directions.** The initial no-results session covered compact-to-wide changes across all four dimensions. A fresh wide session was then resized from 1256×756 to 1000×700 without restarting; the footer remained visible. No simulation result was needed to trigger either transition.

**Pass: compact run followed by wide resize.** At 1000×700, clicked Run 1 hour and waited for completion. The UI reported `Complete · reached t = 3600.000 s` and 3,600 reports. Resized that same results session to 1256×756. Results charts and final energy ledger remained visible above the footer, whose full wide boundary/tolerance text, controls, and five metric tiles remained visible without overlap.

The completed run displayed 1.992 A, 47.841 V terminal voltage, 90.04% SOC, 25.33/25.33 °C wire temperatures, and a −2.976e−8 J residual. The battery did not reach cutoff during the one-hour run, so a cutoff-state screen was not exercised.

## Screenshots

Screenshots are disposable local evidence under `/tmp` and are not committed:

- Fresh compact no-results, 1000×700: `/tmp/electrocad-ux10-1000x700-fresh.png`
- Resized no-results, 1000×756: `/tmp/electrocad-ux10-1000x756-resize.png`
- Resized no-results, 1256×700: `/tmp/electrocad-ux10-1256x700-resize.png`
- Resized no-results, 1256×756: `/tmp/electrocad-ux10-1256x756-resize.png`
- Fresh wide no-results, 1256×756: `/tmp/electrocad-ux10-1256x756-fresh-wide.png`
- Wide hierarchy selection redraw: `/tmp/electrocad-ux10-selection-redraw-wide.png`
- Resize-only wide-to-compact, 1000×700: `/tmp/electrocad-ux10-1000x700-wide-to-compact.png`
- Completed one-hour results at compact size: `/tmp/electrocad-ux10-1000x700-after-run.png`
- Same results after resize to 1256×756: `/tmp/electrocad-ux10-1256x756-after-compact-run.png`

## Follow-up

No new footer/layout task was identified in this pass. A cutoff-state visual check remains unexercised because the one-hour run completed above the configured cutoff. Native Wayland behavior was outside this Xvfb/i3 review.
