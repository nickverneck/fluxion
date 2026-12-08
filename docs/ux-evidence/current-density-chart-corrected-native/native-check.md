# Corrected native current-density chart check

## Finding

The earlier report that the density chart was absent is invalid as a source/layout finding. It recorded a running executable under `target/workbench-ui` but did not record `CARGO_TARGET_DIR` for its build command. Without an override, this standalone prototype's metadata target directory is `prototypes/workbench-ui/target`; `prototypes/workbench-ui/run.sh` selects `target/workbench-ui`. The earlier process may have used that override, but its build-to-process linkage was not recorded and cannot be verified. See the [superseded original report](../fresh-workbench-current-density-chart-critic/report.md), whose raw captures remain preserved.

## Reproduction with the no-height layout

The check used the layout present before the suspected fix: `div().w_full().flex_none().child(current_density_chart.chart)`. No explicit row height or flex-column wrapper was applied. It was built with:

```sh
CARGO_TARGET_DIR=/home/nick/dev/fluxion/target/workbench-ui cargo +1.97.1 build --manifest-path prototypes/workbench-ui/Cargo.toml
```

The no-height run rendered the full-width chart at both requested window sizes. The one-hour demonstration completed with 3,600 reports. Both default wires were Cu AWG12, so the two real series overlap in the plot; their separate outbound/return labels and solid/dashed styles remained visible.

At 1000×700, AT-SPI reported the chart group at 602×312, its details button at 584×29, and the selected sample inspector below it with a 74 px gap in the same content coordinates. At 1256×756, the chart group was 712×314, its details button 694×31, and the sample inspector began 74 px below the chart. Opening the density disclosure exposed the exact report-sample, time-range, axis-range, envelope, and lumped-average/local-`Jz` paragraph. Tab from Wire temp focused the density chart, then proceeded through Current, Terminal/load, Wire temp, and density details buttons in order.

The native test temporarily enabled `org.a11y.Status.IsEnabled` and GNOME toolkit accessibility so AccessKit published a tree. Both settings were restored to `false`; the test application was closed without saving, workspace 4 was restored as active with no test window, the existing Ghostty and Chrome clients were unchanged, and the cursor returned to `(3839,1080)`.

## Artifact provenance

| Run | PID | Executable | SHA-256 | Source SHA-256 | Layout |
|---|---:|---|---|---|---|
| Original critique capture | 824860 | `/home/nick/dev/fluxion/target/workbench-ui/debug/electrocad-workbench-prototype` | `3e6b3ebd9f8f418b1e39cb818e4eadf1eb429f0976ea89b0714f5851fbdd89af` | `5c6a133be91c60d92a6777e70ffc29b462051cee7f838391d515f45fdbf73505` (recorded in original report) | Original report claimed missing chart; build target environment was not recorded |
| Corrected native run | 832449 | `/home/nick/dev/fluxion/target/workbench-ui/debug/electrocad-workbench-prototype` | `2af284a7673736a5808e7cd29c43985b8340dc6686ee5638fa848074f7d42131` | `d9faa48c5b15659a078a3144913d9fdfc5c50b59` at launch | No explicit height; chart rendered |
| Final source rebuild | — | `/home/nick/dev/fluxion/target/workbench-ui/debug/electrocad-workbench-prototype` | `2af284a7673736a5808e7cd29c43985b8340dc6686ee5638fa848074f7d42131` | `175a261d535a9367f1ca32801189ffccf149c7985e91cc1b682ce7bfe21e2bb2` | No explicit height; subsequent edits were limited to formatting and a test-only Clippy iterator cleanup |

The corrected process executable hash matched the target file while running. The final source-only assertion adjustment did not change the non-test binary; a build from the final source produced the same executable hash.

## Captures

- [1000×700 density row after one scroll step](no-height-1000x700-visible-row.png)
- [1000×700 details open](no-height-1000x700-details-open.png)
- [1256×756 full chart](no-height-1256x756-full-chart.png)
- [1256×756 details open](no-height-1256x756-details-open.png)

## Limits

The AT-SPI data and keyboard events were captured on native Wayland under Hyprland 0.57.2. Spoken Orca output and physical keyboard/pointer input were not tested. A separate fresh UX critic remains requested after source review.
