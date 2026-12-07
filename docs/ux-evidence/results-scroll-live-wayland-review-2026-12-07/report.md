# Results scroll live review — 2026-12-07

## Setup

Reviewed the current Workbench on Hyprland 0.57.2, native Wayland, HDMI-A-1 at 3840×2160, scale 1, 30 Hz. Hyprland reported `xwayland=false`. The original desktop had workspace 1 active with Ghostty tiled at `(22,22)`, size 3796×2116. The Workbench opened centered at 1256×756, then the test helper placed it at `(100,100)` for compositor screenshots.

Ran `./prototypes/workbench-ui/run.sh` and used the existing AT-SPI task driver. The one-hour run completed at 3600 s with 3600 reports in approximately 1.23 s. The selected result was `Sample 3600 of 3600 · t = 3600 s`, and status was `Complete · reached t = 3600.000 s`.

For each client size (1000×700 and 1256×756), focused the Results tab and injected `End` through Hyprland, then activated the Ledger and Tolerance controls through AccessKit AT-SPI actions. Screenshots and full/relevant accessibility trees are saved here; the action timeline is in [`task-log.jsonl`](task-log.jsonl), and state comparisons are in [`semantic-state-check.json`](semantic-state-check.json).

## Results scroll behavior

At both sizes, `End` visibly moved the Results content to the energy ledger. The first cumulative entry, `Battery chemical decrease: 344147.72773962107 J`, was visible with the next ledger entry below it. The **Ledger** action also exposed those entries. The **Tolerance** action brought the complete residual-assessment panel into the content viewport, including both tolerance inputs, the Apply & assess button, and the current “NO LIMIT” status.

Evidence:

- [End at 1000×700](end-1000x700.png), [Ledger at 1000×700](ledger-jump-1000x700.png), [Tolerance at 1000×700](tolerance-jump-1000x700.png)
- [End at 1256×756](end-1256x756.png), [Ledger at 1256×756](ledger-jump-1256x756.png), [Tolerance at 1256×756](tolerance-jump-1256x756.png)
- Full AccessKit trees: [`end-1000x700-full.json`](end-1000x700-full.json), [`ledger-jump-1000x700-full.json`](ledger-jump-1000x700-full.json), [`tolerance-jump-1000x700-full.json`](tolerance-jump-1000x700-full.json), and the matching 1256×756 files.

### Live discrepancy at 1000×700

After the injected `End` key at 1000×700, the ledger content moved into view (the first row’s AccessKit extent was y=304, after y=1097 before the key), but the position chip still read `top` and the Up button was unavailable. Activating **Ledger** at the same position refreshed the chip to `middle` and enabled Up. At 1256×756, `End` immediately left the chip at `middle` with Up enabled.

This is a live redraw/state-indicator inconsistency. Content visibility passed, but the 1000×700 position chip does not describe the scrolled content until the Ledger action causes another update. Keep the backlog task open until this is corrected and independently retested.

## State preservation and viewport

At each size, the accessibility snapshots retained the same sample, completion status, all nine run-level energy/residual values, selected Battery role, and project name before and after End, Ledger, and Tolerance. Layout extents changed as expected when scrolling; values did not. The comparison excluding layout extents is recorded in [`semantic-state-check.json`](semantic-state-check.json).

The illustrative circuit scene showed the same default perspective at both client sizes after the scroll checks; the Battery role remained selected. See [1000×700](camera-after-scroll-1000x700.png) and [1256×756](camera-after-scroll-1256x756.png). Camera state was compared visually; the UI has no live internal camera-state inspector. No project fields were edited or saved.

## Limits

All input was generated through Hyprland key injection or AccessKit AT-SPI actions; physical keyboard/mouse input and audible screen-reader speech were not tested. This was a UI behavior check, not an independent validation of the physical model. The viewport remains illustrative and labels itself as not to scale/no field data.

## Cleanup

The Workbench was closed. Workspace 1 is active again with only the original Ghostty client at `(22,22)`, 3796×2116, tiled. `org.a11y.Status.IsEnabled`, `toolkit-accessibility`, and `screen-reader-enabled` were restored to `false`. See [`desktop-before-cleanup.json`](desktop-before-cleanup.json) and [`desktop-after-cleanup.json`](desktop-after-cleanup.json).
