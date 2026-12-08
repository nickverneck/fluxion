# Fresh Workbench current-density UX critic

## Outcome

No new actionable UI defect was reproduced; no backlog item was added. The selected-sample inspector shows both retained conductor density magnitudes with `A/m²`, and the exact disclosure updates with sample navigation. Its copy distinguishes the lumped average from the local analytical cylinder `Jz` preview.

At 1000×700, the compact density row is readable. Expanding exact values can place the lower part of the paragraph below the Results scroll viewport; one activation of the pinned **Scroll Results downward** control reveals the complete paragraph. The row and complete exact values remain accessible. This is ordinary Results scrolling, not a separate defect.

This was an interface review, not a physics-validation run. No project was saved or modified.

## Build and environment

- Date: 2026-12-08 (America/New_York).
- Repository `HEAD`: `76fb86be87ab79e776b75a6b64cd07f992f7cb0f`. The reviewed Workbench source was dirty with the current-density inspector change; source, manifest, lockfile, and executable hashes are in [source-binary-sha256.txt](source-binary-sha256.txt).
- `cargo +1.97.1 build --manifest-path prototypes/workbench-ui/Cargo.toml` passed before launch.
- Native Hyprland 0.57.2 / Wayland (`WAYLAND_DISPLAY=wayland-1`) on HDMI-A-1, 3840×2160, scale 1. Workbench reported `xwayland=false` at both 1256×756 and 1000×700.
- The in-memory `Run 1 hour` completed at 3600 s with 3,600 retained reports, Run #1, and no save.
- Input was delivered through AT-SPI actions and a small repeated-action helper for selecting earlier retained samples. No physical keyboard/pointer or audible Orca/screen-reader output was tested.
- AT-SPI `IsEnabled` and GNOME toolkit accessibility were enabled only for inspection, then restored to their initial `false` values.

## Sample values and display

The default model uses two copper AWG 12 conductors, so both reported magnitudes are equal. The independently computed nominal bare AWG 12 area is `3.3087728761114766e-6 m²`; each inspected exact value equals `abs(I_endpoint) / A` to the displayed binary64 precision. The saved checks are in [observations.json](observations.json).

| Selected report | Current (A) | Each conductor’s endpoint average magnitude (A/m²) | Compact display |
|---|---:|---:|---:|
| 1 / 3600 | 1.9915977471032151 | 601914.3113394271 | 601914.31 |
| 2 / 3600 | 1.9915977345819051 | 601914.307555151 | 601914.31 |
| 995 / 3600 | 1.991595546179759 | 601913.6461612664 | 601913.65 |
| 3599 / 3600 | 1.9915955384195454 | 601913.6438159215 | 601913.64 |

At 1256×756, Previous moved 3600→3599 and Next returned to 3600; the exact disclosure followed the selected report. At 1000×700, the selected sample moved 1→2 with Next, and the exact density values changed accordingly. Fast Previous actions selected sample 995 and sample 1 without changing the completed run. In one adjacent late pair, 3599→3600, the solver’s reported current and density were numerically unchanged at the shown precision, consistent with this run’s settled state; earlier samples demonstrated distinct values.

The row appeared in AT-SPI as a visible Paragraph at both window sizes. Its accessible name includes both conductor values and `A/m²`. Its description states that the endpoint magnitude is conventional current divided by nominal bare AWG area, identifies it as a lumped average without direction or spatial field, and points to the separate cylinder preview. The exact-values Paragraph contained the selected sample time, both full density values, and the same local-versus-lumped distinction. See [hour-run-tree-1256x756.json](hour-run-tree-1256x756.json), [early-tree-1000x700.json](early-tree-1000x700.json), and [next-sample-2-exact-1000x700.json](next-sample-2-exact-1000x700.json).

The local preview separately labels `Jz` and discloses its steady infinite-cylinder, fixed-20 °C assumptions, local +Z convention, omitted return path, and lack of simulation/ledger feedback. Its value can equal the reported average for this uniform solid round-wire case; the visible and accessible labels keep the model roles distinct.

## Layout and invariants

- The complete current-density row fit at 1000×700 and 1256×756. At compact size, scrolling Results down once after opening exact values made the full exact paragraph visible; the pinned sample navigation remained available.
- Previous/Next changed only the retained sample selection. The accessible run ledger still reported cumulative totals at 3600 s. Battery chemical decrease, load energy, and numerical residual were byte-for-byte identical in AT-SPI snapshots before and after sample navigation; the footer’s final summary also remained at 3600 s. See the matching values in [observations.json](observations.json).
- No project was saved. The window remained the default `NEW PROJECT` demonstration and retained Run #1.

## Screenshots

- [One-hour result at 1256×756](hour-run-complete-1256x756.png)
- [Exact values at report 3599, 1256×756](previous-exact-1256x756.png)
- [Exact values at report 995, 1256×756](early-sample-995-exact-1256x756.png)
- [Density row and report 1, 1000×700](initial-sample-1-1000x700.png)
- [Report 1 exact disclosure, initial compact scroll position](initial-sample-1-exact-1000x700.png)
- [Full report 2 exact disclosure after Results scroll, 1000×700](exact-scrolled-sample-2-1000x700.png)

## Cleanup

The Workbench window was closed and no prototype process remained. The active workspace returned to 4 with zero windows; the cursor returned to `(3839,1080)`. The monitor JSON, active-workspace JSON, cursor position, and Hyprland configuration hash match their baseline. The same Ghostty and Chrome clients remained; Chrome’s live page title changed during the review. Toolkit accessibility and AT-SPI `IsEnabled` are `false` again. Before/after state files and the event log are included in this directory.

## Limits

The review used synthetic AT-SPI actions and Hyprland window resizing. It did not verify physical input, human-rated screen-reader speech, high-DPI scaling, or a density chart. This change provides a per-sample numeric readout, not spatial current-density visualization.
