# Native overlay-input gate completion

Date: 2026-12-05  
Environment: Hyprland 0.57.2, native Wayland (`xwayland=false`), RTX 3080, HDMI-A-1 at 3840×2160, scale 1. Synthetic pointer events were sent through Hyprland. No project was saved and no simulation was run.

## Held viewport-error banner

At a 1256×756 client size, the debug build injected a one-shot viewport initialization failure and held the banner with `ELECTROCAD_VIEWPORT_FAULT_HOLD_MS=10000`. The before/after frames show the error banner. The click at global `(950,300)` landed on its fill (RGB `(53,36,31)`). The banner, viewport, and Battery-selection crops are pixel-identical across the click; Battery remained selected. The recovered frame shows the default perspective again, although camera state cannot be inspected while the viewport is unavailable.

The app log records injection followed by recovery, but has no timestamps. Screenshot file times establish 0.600 s from the before-click frame to the after-click frame and 9.356 s from the after-click frame to the recovery frame. They do not establish an exact fault-detection-to-recovery interval. The first exploratory click at `(700,230)` was above the banner and is excluded from this result.

Evidence: [`live/banner/`](live/banner/).

## Canvas-started subthreshold release over Reset

The viewport's top Fit/Reset toolbar is anchored 12 logical pixels from the viewport edges. Its wrapper has no padding and occludes pointer hits. At both tested sizes, the press began one logical pixel above the wrapper on the visible viewport scene and the release landed inside Reset after a 3 px movement:

| Client size | Press → release (client-local) | Result |
|---|---|---|
| 1000×700 | `(725,110)` → `(725,113)` | Camera stayed in the deliberately selected +X view; pixels were identical before and after. Battery remained selected. |
| 1256×756 | `(902,110)` → `(902,113)` | Camera stayed in the deliberately selected +X view; pixels were identical before and after. Battery remained selected. |

The Reset action did not fire, consistent with the headless GPUI overlay regression: a canvas-owned press released on an occluding overlay is not treated as an overlay button click and is not eligible for a canvas pick. These native screenshots do not independently prove pick suppression because no selectable mesh lies beneath the toolbar release point; selection stability is recorded as an observation, not as proof of the pick path. The headless test uses a simulated pick counter and remains the direct pick-gating validation.

Evidence: [`live/toolbar-gesture-1000x700/`](live/toolbar-gesture-1000x700/) and [`live/toolbar-gesture-1256x756/`](live/toolbar-gesture-1256x756/).

## Scope

These checks complete the listed native overlay-input cases using compositor-injected input. They do not validate a physical mouse or trackpad, fractional/high-DPI scale, or display presentation pacing. The debug banner is an injected initialization fault, not a real device-loss test. The desktop was restored to workspace 1 with Ghostty only, HDMI-A-1 at 3840×2160@30 Hz and scale 1; the Workbench was stopped.

The SHA-256 manifest covers every archived evidence file except the manifest itself.
