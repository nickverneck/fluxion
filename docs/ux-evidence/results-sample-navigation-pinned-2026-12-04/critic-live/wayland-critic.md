# Results sample navigation: live Wayland critique

**Date:** 2026-12-04
**Platform:** Hyprland 0.57.2, native Wayland, 3840×2160 at scale 1
**Test process:** PID 295172 on workspace 5; client sizes 1000×700 and 1256×756

## Method

I built the current workbench source with cargo build --manifest-path prototypes/workbench-ui/Cargo.toml, then launched a separate native Wayland process. The existing PID 259162 stayed on workspace 3. I did not move, resize, focus, or close that window.

In the test process I selected Load, changed its resistance to **12 Ω**, applied the value, set the absolute target to **3 s**, and activated **Run Until**. The run completed at 3.000 s with three retained reports at 1, 2, and 3 s. No project was saved.

For both client sizes I captured the Results view at top, middle, and bottom offsets. The driver recorded full named AT-SPI trees, role/state/bounds, accessible actions, and screenshots. Keyboard input was injected through Hyprland; navigation and disclosures were also activated through AT-SPI. The screen reader remained disabled.

## Results

The navigation row stayed visible at all three scroll offsets and kept identical bounds across them at each size. AT-SPI exposed exactly one Previous Button and one Next Button in every captured state.

| Client | Sample row | Previous | Next |
| --- | --- | --- | --- |
| 1000×700 | x=176, y=121, 602×39 | x=652, y=126, 68×29 | x=724, y=126, 45×29 |
| 1256×756 | x=244, y=121, 712×39 | x=830, y=126, 68×29 | x=902, y=126, 45×29 |

The computed bounds check found no overlap between the sample row and Results scroll controls or chart detail buttons; Previous and Next did not overlap each other. The Results accessibility tree contained no camera controls. The screenshots show a clear gap from the scroll hint above and chart cards below.

Focused keyboard Return on Previous changed sample 3 to sample 2. AT-SPI activation of Next changed sample 2 back to sample 3. At the first boundary Previous was unavailable and focus moved to Next; at the last boundary Next was unavailable and focus moved to Previous. These checks passed at both client sizes. The Results scroll position remained at the middle during keyboard and AT-SPI navigation.

The exact-value disclosure was reachable after the chart detail controls in the accessibility tree and opened successfully at sample 2 at both sizes. It exposed full-precision electrical values and end-of-step conductor temperatures. Changing the selected report closed the disclosure.

The selected-sample label showed **Sample 2 of 3 · t = 2 s** while the retained run status and energy ledger continued to identify **3.000 s**. The accessible ledger description explicitly says that selecting a different retained report does not change its cumulative totals. The ledger entries remained the same at sample 2 and sample 3:

- Battery chemical decrease: 571.1805104869966 J
- Battery internal-resistance heat: 3.776008976391048 J
- Load energy: 566.4013464586573 J
- Aggregate wire stored-heat change: 0.9946381544191406 J
- Aggregate wire-to-ambient convection: 0.008516897529150792 J
- Numerical residual: −7.927686285214008×10⁻¹⁵ J

The visible ledger crop was pixel-identical before and after navigation at both sizes: 0 differing pixels out of 205,700 at 1000×700 and 0 out of 277,680 at 1256×756.

## Issue found

**Minor visual reflow on sample change:** in the middle Results view, selecting sample 2 increased the navigation row’s AT-SPI height from 39 px to 41 px and moved the Current chart’s reported top from y=35 to y=37. The Results position remained “middle,” and the two-pixel shift did not obscure or overlap content, but it is measurable during navigation. A follow-up could keep the row’s height fixed across sample states so the chart stack does not move when the selected sample changes.

No other navigation defect appeared in this pass.

## Limitations

Input was synthetic; no physical keyboard or mouse was used. AT-SPI traversal emitted AccessKit signature warnings, though the requested tree nodes, actions, states, descriptions, and bounds were available. This review checked UI behavior, not the numerical validity of the discharge model.

The first capture attempt activated the clipped Load hierarchy item before scrolling it into view, so the action did not select it. I revised the procedure to bring Load visibly into the pane, then completed the run. An intermediate script also treated the exact-values disclosure closing after sample change as an error; the behavior matched the intended disclosure lifecycle and was verified in the completed pass.

## Cleanup

I terminated only critic-owned PID 295172 without saving, restored active workspace 2, and restored accessibility settings to their initial values: AT-SPI IsEnabled=false, toolkit accessibility true, and screen reader false. Workspace 5 disappeared after the test window closed.

PID 259162 remains alive on workspace 3 as a native Wayland window at (100, 100), size 1256×756. Its window address, workspace, geometry, floating state, Wayland status, and mapped state match the baseline record. See [pre-test state](pre-test-state.json), [cleanup state](cleanup-state.json), and [layout overlap checks](layout-overlap-check.json).

## Evidence

Screenshots and AT-SPI trees for each Results offset are in this directory:

- [1000×700: top](results-top-1000x700.png), [middle](results-middle-1000x700.png), [bottom](results-bottom-1000x700.png)
- [1256×756: top](results-top-1256x756.png), [middle](results-middle-1256x756.png), [bottom](results-bottom-1256x756.png)
- [Sample 2 with exact values open at 1256×756](sample-2-exact-wide-expanded-1256x756.png)
- [Sample 2 beside the final 3 s ledger at 1256×756](sample-2-ledger-final-1256x756.png)
- [Final 3 s ledger at 1256×756](ledger-final-after-navigation-1256x756.png)

The repeatable driver, continuation scripts, console logs, full tree snapshots, and ledger comparisons are also retained here.
