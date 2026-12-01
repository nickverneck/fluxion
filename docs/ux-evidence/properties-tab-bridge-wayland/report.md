# Properties tab bridge Wayland retest

Date: 2026-12-01
Platform: Hyprland / Wayland
Build: current `electrocad-workbench-prototype` PID 362067
Fixture: `electrocad.json` in the fixture working directory
Compact viewport: 1000×700
Wide viewport: 1256×756

## Result

The focus bridge worked for the guarded scroll path. At the top, the Properties Up arrow appeared disabled and Down enabled. Clicking Commands opened the palette; Escape returned focus visibly to Commands. Tab then put the visible focus ring on Down. Space moved only the Properties body; the saved summary remained pinned and the simulation result metrics stayed blank. After one scroll step, the same Commands → Escape → Tab path visibly focused Up; Enter scrolled back toward the top without starting a run.

At the top boundary, Tab skipped the disabled Up arrow and focused enabled Down. Tab from Down focused Fit scene; Shift+Tab returned to Down, then Shift+Tab returned to Commands. Fit scene was not activated.

The selected saved point was navigated from P1 to P70 using the route point number field and Go. This changed selection only; no route coordinate was edited or applied. The compact header displayed `Saved · Outbound · P70/70` and `x 69 m · y 0 m · z 0 m`. Its selected context showed P70 and segment P69→P70. At 1256×756, the same summary and the Properties Scroll arrows fit in the inspector header. The simulation status remained `Project opened · next run starts at t = 0 s`; result cards remained blank at both sizes.

## Evidence

- [Down focused at the top boundary](focus-down-at-top.png)
- [Space scrolls the body while the saved summary stays pinned](space-scroll-down.png)
- [Up focused after one scroll step](focus-up-at-middle.png)
- [Enter scrolls back toward the top](enter-scroll-up.png)
- [Disabled Up skipped by Tab](disabled-up-skipped.png)
- [Down to Fit with Tab](down-to-fit-tab.png)
- [Fit back to Down with Shift+Tab](fit-to-down-shift-tab.png)
- [Down back to Commands with Shift+Tab](down-to-commands-shift-tab.png)
- [P70 summary at 1000×700](p70-compact.png)
- [P70 summary and Scroll controls at 1256×756](p70-wide.png)

## Wheel observation

A large pointer-wheel jump moved the inspector body to later route rows. On rechecking the archived [large-wheel screenshot](large-wheel-summary-clipping.png), both `Saved · Outbound · P1/70` and the saved coordinate line are visible in the pinned card; the clipping noted during capture is not supported by the screenshot and is not claimed as a reproduced defect. The wheel distance was not measured.

The app was restored to the saved fixture at 1000×700 on workspace 4. No prompt, coordinate draft, simulation result, save, run, or single-step action was left active.
