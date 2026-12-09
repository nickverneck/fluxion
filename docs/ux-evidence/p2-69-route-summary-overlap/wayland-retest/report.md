# P2 #69 native Wayland retest

## Scope and build

Retested the frozen ElectroCAD release binary under Hyprland Wayland using the disposable fixture `docs/ux-evidence/fresh-workbench-ux-critic-round55/fixture-all-anchors-v5.json`. The fixture was not saved; no Save or Save As action was used. The fixture file remains unmodified.

- Requested source fingerprint: `aa09229ba5a614b33dffe518ec22a3504d309ab548fefebca17cd6eb2ee073a2`
- Verified release binary: `prototypes/workbench-ui/target/release/electrocad-workbench-prototype`
- Verified binary SHA-256: `ab189b1c27aadefe774ebcae3690123b11a2c87d26ff730fc9c176a3036b12ed`
- Fixture SHA-256: `26ce57284b3b8d2aecd0e018a3f841936a48ec5fa6d16c12ca94e291f91743ba`
- Session: Hyprland 0.57.2, native Wayland (`xwayland=false`), HDMI-A-1 at 3840×2160, scale 1.
- Tested window sizes: 1000×700 and 1256×756, with Viewport and Results open.

## Result

**Pass for the P2 #69 route-summary overlap acceptance states.** Before and after XYZ → route measurement, the saved route summary, saved coordinates, exact-overlap hint, query controls, actions, measurement result and full caveat remained readable and reachable at both sizes. The result card never covers the saved summary.

At 1000×700, the measured centerline result parent bounds were `[797,222,184,130]`; the saved-summary parent bounds were `[797,364,184,107]`. At 1256×756, result bounds were `[977,349,256,114]`; summary bounds were `[977,97,256,88]`. In each case the bounds do not intersect. The actions and query controls also had visible bounds: Inspect and Point controls at `[797,475,90,29]` and `[891,475,90,29]` at compact size, and `[977,189,126,31]` and `[1107,189,126,31]` at wide size. Measure was visible at both sizes.

The screenshots show painted text, not only accessibility geometry: the full result reads `Distance to centerline: ≈58.3095 cm; Nearest XYZ (40 cm, 0 m, 2 m); Zero-based segment index: 1; fraction 0.4000; station 2.4 m. Distance uses the ideal saved centerline; nearest XYZ is rounded to f64. No surface clearance, contact, or connectivity.` The saved summary reads `Saved · Outbound · P1/3`, `x 0 m · y 0 m · z 0 m`, and `At exact overlaps, clicks keep this route; switch roles in the Design hierarchy.`

AT-SPI extents are bounds for the accessible parent/card, not text-glyph ink bounds. The screenshots are the evidence for the painted text and its visibility; `state-comparison.json` records both evidence forms separately.

Activating Same route after the query removed the centerline-result node and restored the saved summary at both sizes. On compact size the summary returned to `[797,97,184,107]`; on wide size it remained visible at `[977,97,256,88]`.

## Interaction, run state, and camera

The compact Measure button gained keyboard focus (`focused=true` at `[913,170,68,29]`), showed its focus outline, and activated with Space. The measured result remained visible. Wide Results Tab/Shift+Tab snapshots show focus on the Point controls and Inspect actions. The compact Ledger jump and Results upward buttons scrolled the central Results content while the right inspector summary/result remained visible. Sending Home while the Ledger jump button retained focus did not return the panel to its plot section; the dedicated Results scroll controls did move the content. This separate shortcut observation did not affect P2 #69 visibility or the working compact scroll controls.

The selected Design item remained `Outbound wire: Cu · AWG 12 · 3.00 m`. The one-hour simulation stayed complete at sample 3600/3600 with 3600 reports. The current, terminal voltage, SOC, wire temperatures, and energy ledger values were identical in the pre-measure, compact, and wide snapshots. The viewport camera and route geometry were pixel-identical in a crop of the central viewport before and after measurement (602×346 crop, zero changed pixels; the scale stayed 2 m).

## Restoration

Closed the workbench through the compositor without saving. Restored toolkit accessibility and AT-SPI status to their original disabled state; screen reader stayed disabled. Restored cursor to `(3839,1080)`. Hyprland returned to workspace 4 with no active window; the pre-existing Ghostty and Chrome clients retained their original workspaces and geometry. Chrome’s title showed a newer quoted price afterward; the test did not interact with Chrome. Monitor mode, resolution, scale, and refresh rate were unchanged. See `desktop-before.json`, `desktop-after.json`, and `restoration-check.json`.

## Evidence index

- `state-comparison.json`: exact run invariants, AT-SPI bounds, focus and camera comparison.
- `compact-camera-before-query.png`, `compact-camera-after-query.png`: camera invariance pair.
- `measured-viewport-1000.png`, `measured-results-1000.png`, `measured-viewport-1256-final.png`, `measured-results-1256-final.png`: measured acceptance states.
- `xyz-route-before-measure-results-1000.png`, `xyz-route-before-measure-results-1256.png`: pre-measure compact and wide states.
- `compact-same-route-cleared.png`, `same-route-after-measure-wide-viewport.png`: cleared-result and restored-summary states.
- `compact-measure-keyboard-focus.png`, `compact-measure-space-activated.png`: compact keyboard focus and activation.
- `compact-results-ledger-jump.png`, `compact-results-up-3.png`: compact Results scrolling.
- `measured-viewport-tree-1256-final.json`, `measured-results-tree-1256-final.json`, plus per-case snapshots: AT-SPI state and parent extents.
- `desktop-before.json`, `desktop-after.json`, `restoration-check.json`: desktop restoration evidence.
