# Accessible energy ledger Wayland retest

Date: 2026-12-04
Platform: native Wayland on Hyprland
Critic workbench PID: 289126
Input: synthetic AT-SPI actions, injected keyboard input, and injected pointer clicks only.

## Result

The corrected ledger passes the name-based accessibility check at both 1000×700 and 1256×756. Each of its six ListItems exposes one complete shortest-round-trip joule value in its accessible name, and each retains its sign or boundary explanation in the accessible description. The `Atspi.Text` interface is unavailable on these ListItems; the values are readable from the exposed names as requested by the fallback acceptance condition.

The run used a 12 Ω resistive load and completed `Run Until 3 s` at `Complete · reached t = 3.000 s`. It retained three reports. After navigating from sample 3 at 3 s to sample 2 at 2 s, the selected-sample label changed while all six ledger names, values, and descriptions stayed identical. The `Run energy ledger` description continued to state that these are cumulative totals through `3.00000000000000000e0` seconds and that changing the retained sample does not change the ledger. The tolerance panel continued to expose `NO LIMIT · choose and apply both tolerances`.

## Exposed row names and occurrence counts

The counts below were checked against the complete AT-SPI tree at each viewport size. Every value occurred exactly once in its ListItem name. `accessible-name-audit.json` contains the exact names, values, descriptions, per-size counts, sample-navigation comparison, and direct Text-interface probe.

| ListItem accessible name | Value occurrences in name |
|---|---:|
| `Battery chemical decrease: 571.1805104869966 J` | 1 |
| `Battery internal-resistance heat: 3.776008976391048 J` | 1 |
| `Load energy: 566.4013464586573 J` | 1 |
| `Wire stored heat · aggregate: 0.9946381544191406 J` | 1 |
| `Net wire-to-ambient convection · aggregate: 0.008516897529150792 J` | 1 |
| `Numerical residual: -0.000000000000007927686285214008 J` | 1 |

There were exactly six ledger ListItems at each size. Positive/negative meanings remained available for the battery chemical change, wire stored heat, signed wire-to-ambient convection, and residual. The load row retained its external-boundary meaning; battery internal-resistance heat retained its boundary and battery thermal-storage caveat. The full text is recorded in the audit JSON and tree snapshots.

Direct `Atspi.Text.get_text` probes on all six ListItems returned `Unknown interface 'org.a11y.atspi.Text' (1)`. No row value was missing or duplicated in its exposed accessible name.

## Sample navigation and visuals

- Completion tree: [run-complete-full-1000x700.json](retest-live/run-complete-full-1000x700.json) reports `Sample 3 of 3 · t = 3 s`.
- After Previous: [sample-two-full-1000x700.json](retest-live/sample-two-full-1000x700.json) reports `Sample 2 of 3 · t = 2 s`; its six ledger names and descriptions match the completion tree exactly.
- Full trees, Text snapshots, and focused audit: [1000×700 tree](retest-live/ledger-1000x700.json), [1256×756 tree](retest-live/ledger-1256x756.json), [audit](retest-live/accessible-name-audit.json).
- Screenshots: [1000×700](retest-live/ledger-1000x700.png) and [1256×756](retest-live/ledger-1256x756.png).

I compared both screenshots pixel-for-pixel with the previous critic captures at the same sizes. Their dimensions and pixels are identical, so the visible rounded-value formatting and ledger layout are unchanged.

The first automation attempt encountered a driver-only timing race because Run Until switched directly to Results before the script's next exact-name lookup. I continued from that already completed run and captured the full completion state; the simulation was not rerun. No project was saved.

## Cleanup

Only critic PID 289126 was closed. AT-SPI was restored to disabled, toolkit accessibility to `true`, screen-reader mode to `false`, and workspace 2 is active. PID 259162 remains alive on workspace 3 at `(100,100)`, 1256×756, native Wayland, with the same Hyprland address `0x55a37f549440` recorded before the retest. See [starting state](retest-live/initial-state.json), [pre-cleanup state](retest-live/pre-cleanup-state.json), and [verified cleanup state](retest-live/cleanup-state.json).
