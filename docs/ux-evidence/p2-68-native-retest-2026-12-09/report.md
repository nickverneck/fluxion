# P2 #68 native Wayland route reachability retest

Date: 2026-12-09 (America/New_York)

## Frozen implementation and environment

- Source SHA-256: `a9662bf32e4393ea356738051639251361122d1ee5876e01cf12b6e577042070`
- Source file: `prototypes/workbench-ui/src/main.rs`
- Release binary: `/home/nick/dev/fluxion/prototypes/workbench-ui/target/release/electrocad-workbench-prototype`
- Binary SHA-256: `5d3fae704a1ebae4adf95a1d7c7d104f41573a14062663277ca9ccd132e2411f`
- Native Hyprland 0.57.2 Wayland session, HDMI-A-1 at 3840×2160 scale 1; Workbench compositor client reported `xwayland=false`.
- Tested at 1000×700 and 1256×756. A disposable floating window used workspace 4.
- Fixture: `docs/ux-evidence/fresh-workbench-ux-critic-round55/fixture-all-anchors-v5.json`; no Save or Save As action was used.

## Retest findings

At 1000×700, the full ideal-centerline warning is visible before Measure. After measuring, the warning above the result becomes the compact `View-only query · not saved.` note, while the result card retains its full caveat: the answer is distance to an ideal saved centerline and does not report conductor surface clearance, physical contact, or electrical connectivity.

The query `(0.4, 0.3, 2.5) m` returned nearest centerline point `(0.4, 0, 2) m`, distance `0.58309518948452999 m`, zero-based segment 1, fraction 0.4, and route station 2.4 m. Captures: `query-entered-before-measure-1000x700.png` and `measured-result-1000-viewport.png.png`.

Keyboard reachability passes in the compact Results view. Tab from Measure reveals and focuses Point; Shift+Tab from the mode selector reveals and focuses Inspect. Both rows are fully visible and show focus rings (`tab-from-measure-to-point-controls-1000.png`, `shift-tab-from-mode-to-inspect-1000.png`). Direct AT-SPI GrabFocus on the initially clipped Inspect row sets focus but does not scroll it into view; ordinary keyboard navigation does reveal it (`direct-grabfocus-inspect-measured-1000.png`).

Point activation with Enter, Space, and a compositor pointer click opens the route point controls and focuses the one-based route point number field. Inspect activation with Enter, Space, and pointer changes the camera framing only. Hyprland `send_shortcut(Enter)` did not synthesize activation; a physical-like evdev UInput `KEY_ENTER` event did. UInput `KEY_SPACE` also activated the controls. This is a test-injection distinction, not an application keyboard failure. Point and Inspect evidence is in `point-controls-enter-results-1000.png`, `point-controls-space-results-1000.png`, `point-controls-pointer-results-1000.png`, `inspect-uinput-enter-viewport-1000.png`, `inspect-space-results-uinput-1000.png`, and `inspect-pointer-viewport-1000.png`.

At 1256×756, Tab and Shift+Tab also reveal the complete Point and Inspect actions with focus rings (`point-focus-1256-results.png`, `inspect-focus-1256-results.png`). The measured result and full caveat remain visible (`measured-result-1256-results.png`).

A completed one-hour run remained at sample 3600 of 3600, `t = 3600 s`, with 3600 reports. The exact cumulative ledger entries and residual are preserved in `invariance-comparison.json`: battery chemical decrease 343995.8797371008 J; battery internal-resistance heat 1141.3306836044464 J; load energy 342399.2050813232 J; aggregate wire stored heat 22.221202244263974 J; signed aggregate wire-to-ambient convection 433.1227699198868 J; numerical residual `8.961194453149801e-9 J`. Results-view AT-SPI snapshots after focus/reveal, measurement, Point, and Inspect match the pre-measure run values. Viewport snapshots omit the unmounted Results ledger/chart nodes, so the comparison checks their shared design, selection, run-completion, and final-tile state instead.

Switching to Same route after measurement clears the old result and repins the saved route summary and actions. Both Views were captured at 1000×700 and 1256×756; the post-measure wide Viewport capture is `same-route-after-measure-1256-viewport.png`.

## Wide-layout overlap follow-up

At 1256×756 in XYZ→route mode, the pre-measure XYZ controls overlap the pinned `Saved · Outbound · P1/3` summary. After Measure, the result card also overlaps that summary: AT-SPI bounds are result `[977,222,256,114]` and summary `[977,239,256,88]`; the screenshot shows the result card obscuring some summary text. This overlap is absent at 1000×700, where the result and summary stack vertically. Evidence: `xyz-mode-1256-viewport-before-measure.png`, `xyz-mode-1256-viewport-full-atspi.json`, and `measured-result-1256-results.png`. This is a separate responsive-layout follow-up; no product source or backlog was changed during this retest.

## Restoration and evidence

The Workbench process was closed with SIGTERM after capture, without saving the disposable fixture. Workspace 4 was the original active workspace and remained active. The original Ghostty and Chrome clients retained their workspace, geometry, and native Wayland backend. Cursor returned to `(3839,1080)`; toolkit accessibility, screen reader, and AT-SPI are all disabled as before. `restoration-check.json` records the comparison; `desktop-before.json` and `desktop-after.json` retain the underlying desktop observations.

`invariance-comparison.json` contains the view-aware machine-readable state comparison. `captures.sha256` lists SHA-256 values for all evidence files other than itself. Verify it from the repository root with:

```sh
sha256sum -c docs/ux-evidence/p2-68-native-retest-2026-12-09/captures.sha256
```
