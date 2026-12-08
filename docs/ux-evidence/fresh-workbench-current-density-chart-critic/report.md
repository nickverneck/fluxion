# Fresh Workbench current-density chart Wayland critique

## Corrected outcome: original omission is invalid

The original missing-chart conclusion is superseded. The report below recorded a Cargo build command and a running executable under `/home/nick/dev/fluxion/target/workbench-ui`, but it did not record `CARGO_TARGET_DIR` or otherwise establish that the launched executable came from the recorded command. With no target override, `cargo metadata` for this standalone prototype reports `/home/nick/dev/fluxion/prototypes/workbench-ui/target`; `prototypes/workbench-ui/run.sh` explicitly selects `/home/nick/dev/fluxion/target/workbench-ui`. The original process provenance is therefore incomplete, and its missing-row capture is not valid evidence of a source/layout defect.

A corrected native check rebuilt the original no-fixed-height layout using `CARGO_TARGET_DIR=/home/nick/dev/fluxion/target/workbench-ui cargo +1.97.1 build --manifest-path prototypes/workbench-ui/Cargo.toml`, then launched that exact target. The current-density chart rendered at both 1000×700 and 1256×756. The active AT-SPI tree contained the named chart group, the full `A/m²` and lumped-average/local-`Jz` description, its disclosure, and the exact detail paragraph when opened. Native Tab from Wire temp reached the density chart, and traversal continued through all four chart disclosures. The sample inspector remained below the chart without overlap. The working tree keeps the original intrinsic-height row; no fixed 352 px height was needed.

The captured original process was PID 824860, executable SHA-256 `3e6b3ebd9f8f418b1e39cb818e4eadf1eb429f0976ea89b0714f5851fbdd89af`, with recorded source SHA-256 `5c6a133be91c60d92a6777e70ffc29b462051cee7f838391d515f45fdbf73505`. The corrected no-height process was PID 832449 at the same target path, SHA-256 `2af284a7673736a5808e7cd29c43985b8340dc6686ee5638fa848074f7d42131`. The final source SHA-256 is `d64edc4cf122ed3dedcb3797b75b540510876c692386702b375f249dee8ca5a4`; formatting the test-only assertion did not change the runtime binary SHA. Details, bounds, screenshots, and desktop restoration are in [the corrected native check](../current-density-chart-corrected-native/native-check.md).

The raw captures below are preserved as historical data from the original process and remain useful for documenting the review actions. Their conclusion is superseded by the provenance-correct no-height run.

## Original conclusion, now superseded

The native review reproduced a blocking display defect. The new full-width current-density chart does not render at either 1000×700 or 1256×756. The existing Current, Terminal/load, and Wire temperature charts render; the Y-axis note and selected-sample inspector follow them with no density plot between. The selected-sample inspector does show two distinct endpoint averages, but it does not replace the requested time-series chart.

No project was saved and no application source was edited. The changed Return wire gauge and completed run lived only in the prototype process and were discarded when its window closed.

## Build and run

- Built with `cargo +1.97.1 build --manifest-path prototypes/workbench-ui/Cargo.toml`; build passed.
- Ran the newly built `/home/nick/dev/fluxion/target/workbench-ui/debug/electrocad-workbench-prototype` on Hyprland 0.57.2, Wayland display `wayland-1`, HDMI-A-1 at 3840×2160, scale 1. The native window reported `xwayland=false` at both requested sizes.
- Live process SHA-256 `3e6b3ebd9f8f418b1e39cb818e4eadf1eb429f0976ea89b0714f5851fbdd89af` matched the workspace binary. The matching Workbench source SHA-256 was `5c6a133be91c60d92a6777e70ffc29b462051cee7f838391d515f45fdbf73505`; see [live process and source hashes](live-process-binary.txt).
- In memory, changed Return from Cu AWG12 to Cu AWG14; Outbound remained Cu AWG12. The default one-hour run completed at 3600 s and retained 3600 reports. The selected final report exposed `601756.36 A/m²` for Outbound and `956830.09 A/m²` for Return.
- The >512-report notice, “Charts show a min/max envelope of actual samples. All reports retained,” appeared at both sizes. Saved captures include [compact top](chart-focus-start-1000x700.png), [compact axis-note position](density-axis-scroll-1000x700.png), [wide one-hour view](hour-run-complete-1256x756.png), and [wide axis-note position](results-down-1-1256x756.png).

## Original captured observations (not reproduced in corrected build)

At the settled middle scroll position around the Y-axis note, the 1000×700 and 1256×756 screenshots show the bottom of the three existing cards followed by the Y-axis explanation and sample data. There is no fourth, full-width density chart row. The same is true at the top Results position.

The AT-SPI snapshots at both sizes contain the three existing chart groups and their three detail buttons. No “Wire current density chart” group or “Show exact data details for Wire current density chart” button appears. Because these controls are absent, I could not verify the density plot’s line colors/patterns, chart caption/unit, or chart disclosure text/open-close behavior. The sample inspector still names the two distinct `A/m²` values and explains their lumped-average/local-`Jz` distinction.

Native Tab traversal confirmed the omission at both sizes. From Previous, focus moved to Next, Current, Terminal/load, Wire temp, then **Current chart details**; it skipped the density chart group. After the three existing chart disclosures, focus moved to sample details and then presentation/property controls; the density disclosure was skipped. Shift+Tab traversed the same existing controls in reverse. The available chart cards and detail buttons showed visible focus borders in screenshots. See [compact forward traversal](focus-traversal-1000x700.json), [compact reverse traversal](shift-focus-traversal-1000x700.json), [wide forward traversal](focus-traversal-1256x756.json), and [wide reverse traversal](shift-focus-traversal-1256x756.json).

The implementation source had a `results-current-density-chart` debug selector and placed its chart inside the full-width row. Native AT-SPI does not expose that debug selector, so the original live capture searched by the expected accessible name and focus stop. Because the target-directory environment was not recorded, the original process/source hashes do not establish that this was the executable produced from the recorded build command. The corrected build did expose the group and focus stop; see the correction above.

## Other checks

- The explicit **Show local conductor field preview**, **Show cumulative energy ledger**, and **Show energy residual tolerance assessment** targets landed at their sections at both sizes. The ledger jump exposed its heading and first entry; the tolerance jump exposed both inputs. Captures and trees: [1000×700 targets](field-preview-1000x700.json), [ledger](ledger-target-1000x700.json), [tolerance](tolerance-target-1000x700.json), and the corresponding [1256×756 field preview](field-preview-1256x756.json), [ledger](ledger-target-1256x756.json), and [tolerance](tolerance-target-1256x756.json).
- Previous/Next changed the selected report and returning to report 3600 restored its sample values. The cumulative ledger panel and key ledger entries were unchanged; [ledger-invariance.json](ledger-invariance.json) records the equality.
- A synthetic End keystroke sent while the Previous control retained focus did not move the panel from its middle position. The explicit Ledger jump passed; the Results-tab shortcut context was not focused independently, so this is recorded as an input-context limitation rather than a second defect.
- One initial prototype process exited before a later scroll check, with no diagnostic captured. I restarted it, repeated the in-memory gauge edit and one-hour run, and completed the remaining checks without another exit.

## Cleanup and limits

The test window closed without saving; the prototype process is absent. Active workspace 4, the original Ghostty and Chrome client identities, monitor geometry/state, cursor `(3839,1080)`, Hyprland config hash, GNOME toolkit-accessibility value, AT-SPI `IsEnabled`, and screen-reader setting match their initial state. See [restoration-check.json](restoration-check.json) and [cleanup-summary.txt](cleanup-summary.txt).

Inputs were delivered by AT-SPI actions and synthetic Hyprland keyboard/pointer events. Physical keyboard/pointer use and audible Orca output were not tested. This was a UX review, not a physics-validation run.
