# Native Wayland overlay-dispatch check

Date: 2026-12-01

## Setup

- Hyprland 0.57.2, native Wayland (`xwayland=false`), 3840×2160 output at scale 1.
- Disposable workbench window on workspace 4, 1000×700 client size. No project was saved, no geometry was edited, and no simulation was run.
- Ran the debug binary with `ELECTROCAD_VIEWPORT_FAULT=init-once`.

## Findings

At 1000×700, the workbench log reported an injected initialization failure at an 894×577 render target and then reported recovery after a successful draw. The client size was verified as 1000×700. I did not capture a frame with the error banner visible: the sampled app frames already showed the recovered viewport. The recovery screenshot is [1000-recovered-before.png](1000-recovered-before.png).

A pointer click on the collapsed `View controls` toggle expanded the camera axes and snap controls. The Battery selection and visible camera orientation remained the same in the before/after screenshots, so this click produced no observed canvas selection or orbit. See [1000-controls-open.png](1000-controls-open.png). This is a limited dispatch check: I did not place a known rendered role under the clicked toggle, so it does not establish general hit-test occlusion.

## Unverified

- The injected error banner was too brief for a confirmed screenshot or a pointer test. Error-banner visibility and event dispatch during the fault remain unverified.
- `draw-once`, the Fit and Reset buttons, the individual snap buttons, and the 1256×756 client size were not exercised in this bounded check.
- No conclusion is made about whether those untested overlays prevent canvas pick-through.

The temporary window rule was disabled, the test app was closed, and focus returned to the user's original workspace. The failed capture bursts were removed; only the two distinct recovered-state screenshots remain.
