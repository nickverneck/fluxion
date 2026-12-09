# P2 #68 native Viewport focus follow-up

Date: 2026-12-09 (America/New_York)

## Frozen build and environment

- Source: `prototypes/workbench-ui/src/main.rs`, SHA-256 `a9662bf32e4393ea356738051639251361122d1ee5876e01cf12b6e577042070`
- Release binary: `prototypes/workbench-ui/target/release/electrocad-workbench-prototype`, SHA-256 `5d3fae704a1ebae4adf95a1d7c7d104f41573a14062663277ca9ccd132e2411f`
- Hyprland 0.57.2, native Wayland (`xwayland=false`), HDMI-A-1 at 3840×2160, scale 1.
- Disposable fixture: `docs/ux-evidence/fresh-workbench-ux-critic-round55/fixture-all-anchors-v5.json`. No Save or Save As action was used.

## Native keyboard check

The fixture was run to 3600 s / 3600 reports, measured in XYZ→route mode at `(0.4, 0.3, 2.5) m`, then switched to Viewport. At both 1000×700 and 1256×756:

- With Measure focused, Tab focused Point and scrolled its full action bounds into view.
- With the target-mode selector as the Shift+Tab source, Shift+Tab focused Inspect and scrolled its full action bounds into view.
- Captures show the visible focus outline for each action: [compact Tab](tab-point-viewport-1000.png), [compact Shift+Tab](shift-tab-inspect-viewport-1000.png), [wide Tab](tab-point-viewport-1256.png), and [wide Shift+Tab](shift-tab-inspect-viewport-1256.png).

AT-SPI reports each focused action inside the Workbench window: compact Point `[890,435,91,31]`, compact Inspect `[797,435,91,31]`, wide Point `[1106,400,127,31]`, and wide Inspect `[977,400,127,31]`. The measured result remains mounted and visible. Full bounds and state comparisons are in [invariance-comparison.json](invariance-comparison.json).

The shared project-open status, selected Outbound wire, completed run, full measurement result and caveat, saved-route summary text, and final wire-temperature tile match before and after focus traversal. The Results ledger is unmounted in Viewport; the preceding [full native retest](../p2-68-native-retest-2026-12-09/report.md) contains the Results-view ledger invariance evidence.

## Layout observation

The AT-SPI rectangles for the result status and saved-route summary intersect vertically by 28 px in Viewport at both sizes. The intersection hides the summary’s upper portion, but both focused action rows sit below the result bounds and remain fully visible. This confirms the separate summary-overlap issue does not block P2 #68’s Viewport focus paths. See the measured captures and bounds in `invariance-comparison.json`.

## Restoration

The app was closed without saving. Workspace 4, cursor position, monitor configuration, existing Ghostty and Chrome clients, toolkit accessibility, screen reader, and AT-SPI state were restored. See [restoration-check.json](restoration-check.json), [desktop-before.json](desktop-before.json), and [desktop-after.json](desktop-after.json).

The `captures.sha256` manifest covers the evidence files in this directory except itself. Verify it from the repository root:

```sh
sha256sum -c docs/ux-evidence/p2-68-viewport-focus-wayland-followup-2026-12-09/captures.sha256
```
