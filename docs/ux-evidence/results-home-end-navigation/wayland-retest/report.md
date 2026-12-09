# Native Wayland Results Home/End retest

## Build and setup

Retested the frozen P3 #70 build in native Hyprland Wayland (`xwayland=false`) using the disposable V5 fixture `docs/ux-evidence/fresh-workbench-ux-critic-round55/fixture-all-anchors-v5.json`. The source SHA-256 was `db4caca9ed1bd3a8387a13295bb77467fe6bb6ff5b0d9738c1618dd79171f1f8`; the binary SHA-256 was `0026adc79a38e7983a198c9df8b014cbb5e00f6459c41d303278282530cacbff`. Both hashes are recorded and verified in `source.sha256` and `binary.sha256`.

## Results

At both **1000×700** and **1256×756**, I directly focused the Results Ledger and Tolerance controls through AT-SPI, then injected actual evdev UInput `KEY_HOME` (code 102) and `KEY_END` (code 107). For each control and size, Home moved Results to the plots/top and End moved it to the ledger region. AT-SPI reported the same control remained focused after both key events in all eight cases. The ledger view is reported as the panel's `middle` scroll position because that is its accessible position label.

The selected sample remained **3600 of 3600 at 3600 s**, and status remained **Complete · reached t = 3600.000 s**. All four chart summaries (3600 reports each), the full energy-ledger list, and the sampled field/temperature report values matched the initial Results snapshot in every navigation snapshot. Exact before/after values and focus/scroll states are in `state-comparison.json` and the corresponding JSON trees and PNG captures.

The dedicated Ledger and Tolerance controls were clicked as a sanity check. The dedicated Results Up control also moved the Results content upward; its accessible description explicitly says this changes only Results scroll position and not the viewport camera. No viewport-camera action was sent during Home/End, and the same Results control retained focus. The AT-SPI tree does not expose a numerical camera pose, so the comparison establishes no camera input or camera-affecting action occurred, rather than an independently sampled camera transform.

The UI exposes no explicit run identifier in the captured accessibility tree. The completed run was therefore compared by its completion status, selected sample/time, and 3600-report chart summaries; no run-id equality claim is made.

## Restoration

Closed the workbench without saving. Restored the original empty workspace 4, cursor position `(3839, 1080)`, HDMI-A-1 mode/scale, and pre-existing Ghostty and Chrome clients and placements. Restored toolkit accessibility and the AT-SPI bus to their recorded disabled states; the screen reader remained disabled. `restoration-check.json` records all comparisons and reports `restoration_complete: true`. Chrome's title changed with its live page contents, while its process, workspace, and placement were unchanged.

## Evidence files

- `*-from-*-focus.png` / `.json`: Home and End result captures and AT-SPI snapshots at both sizes.
- `uinput-key-events.jsonl`: actual key press/release events.
- `input-log.jsonl`: focus, dedicated controls, and capture actions.
- `state-comparison.json`: machine comparison of focus, sample/time, status, charts, ledger, and camera-input evidence.
- `desktop-before.json`, `desktop-after.json`, `restoration-check.json`: desktop and accessibility restoration.
- `captures.sha256`: checksums for all evidence files except the manifest itself.

No product source or backlog files were changed for this retest, and no commit was made.
