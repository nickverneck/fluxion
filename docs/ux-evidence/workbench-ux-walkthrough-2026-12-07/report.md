# Native Wayland workbench walkthrough — 2026-12-07

## Scope and setup

Reviewed current `HEAD` (`969ae8d Add Shockley diode series resistance`) on Hyprland 0.57.2, native Wayland, workspace 1, HDMI-A-1 at 3840×2160/30 Hz and scale 1. The application reported `xwayland=false`. The starting desktop had only Ghostty, at `(22,22)` with a 3796×2116 tiled client area. ElectroCAD launched as a floating 1256×756 window centered at `(1292,702)`.

Launch command: `./prototypes/workbench-ui/run.sh`. For inspection, the floating app was resized/moved by the existing Wayland walkthrough helper to `(100,100)` at 1000×700 and 1256×756. Screenshots are actual compositor captures made with `grim -g '100,100 WIDTHxHEIGHT …'`. UI actions used the app’s AccessKit AT-SPI actions and a Hyprland-generated `End` key while the Results tab had focus. AT-SPI was temporarily enabled for the inspection and is restored to disabled. No project edit or save was made.

The helper was [`task_driver.py`](../full-workbench-task-critic-wayland-2026-12-04/live/task_driver.py). The exercised calls were `d.click_action('Run 1 hour')`, `d.resize(1000, 700)`, `d.exact('Show Results view').grab_focus()`, `d.send_key('END')`, two `d.click_action('Scroll Results upward')` calls, and `d.resize(1256, 756)`. It captures the selected client crop with `grim -g '100,100 {width}x{height} …'`. Initial compositor checks used `hyprctl monitors -j`, `hyprctl activeworkspace -j`, and `hyprctl clients -j`.

## Walkthrough

- Inspected the initial Design view, hierarchy, read-only physical assumptions, battery inspector, direct-wgpu illustrative viewport, and simulation controls at 1256×756. The canvas explicitly says `NOT TO SCALE · NO FIELD DATA`; the workbench states that its reduced-order results are approximate.
- Activated **Run 1 hour**. The run completed at 3600 s with 3600 reports in about two seconds of wall time and switched to Results.
- At 1000×700, inspected the result plots, energy display controls, final metric cards, Results `Home`/`End` scroll cue, and bounded Results Up control. Resized back to 1256×756 and inspected the same Results layout.
- The completed run reported 1.992 A, 47.841 V terminal, 90.04% SOC, 25.33 °C on each wire, and a −2.976060×10⁻⁸ J residual with tolerance explicitly unset. This was an interaction review, not an independent physics validation.
- AT-SPI exposed named hierarchy roles, current/terminal/temperature chart summaries with report count, time span and displayed range, and named entry fields with current values. Orca/screen-reader speech was not tested.

## Findings

### Observed strengths

- The dark three-pane layout is visually coherent: project/hierarchy left, central viewport or Results, and a context inspector right. Design, Library, Viewport, and Results are separated by visible tabs.
- The [initial Design view at 1256×756](screenshots/default-1256x756.png) establishes the default layout and its model-limit banners.
- The scene and fidelity notices make the prototype’s display/model limits explicit. The viewport labels its scene illustrative, and the UI does not present it as field data.
- At both tested sizes, the three time plots fit in the central Results area. The 1000×700 view retains the final run cards and simulation controls without obscuring the status. At 1256×756 the wider hierarchy values and energy-ledger explanatory text have more room.
- Compact hierarchy and Properties panels show directional overflow cues, and the bottom simulation area labels the absolute target-time entry and run controls.

### P2 — Results End skips the visible energy amounts at 1000×700

**Observed:** With the selected Results tab focused, `End` changed the position indicator to `bottom` and exposed the residual-tolerance card, but all individual energy-ledger rows had scrolled above the Results content viewport. The ending screenshot consequently shows an empty ledger card tail before the tolerance section. Two bounded **Scroll Results upward** actions bring the final wire-to-ambient entries into view, but the first ledger rows remain farther up. This is reproducible in [the End capture at 1000×700](screenshots/confirmed-end-1000x700.png); the matching AccessKit positions and labels are in [the Results tree snapshot](one-hour-results-ledger-1000x700.json). The full completion view is [here](screenshots/one-hour-results-initial-1000x700.png).

**Task:** Adjust the Results bottom anchor/copy or add a ledger-focused stop so `End` exposes useful ledger amounts while keeping the tolerance assessment reachable. At 1000×700 and 1256×756, verify that users can find both the cumulative energy entries and tolerance controls without losing the selected sample, simulation state, or viewport state. The numerical data remained in the accessible tree; this finding concerns visual discoverability.

## Not inspected

- Physical pointer/keyboard input and audible screen-reader output. All UI actions were compositor-generated or invoked through AccessKit.
- High-DPI scaling above 1×, X11, monitor hotplug, and GPU/display-pacing behavior.
- Actual schematic editing, material changes, Save/Open, command palette commands, field sampling, or physical viewport picking. No model input was changed.

## Desktop cleanup and evidence

The app was closed after capture; the active workspace was returned to 1. The expected restored state is the original Ghostty client at `(22,22)`, size 3796×2116, tiled, with no ElectroCAD client. AT-SPI `IsEnabled` was set back to false. Exact post-cleanup compositor state is saved in [`cleanup-state.json`](cleanup-state.json).

Screenshots are in [`screenshots/`](screenshots/), with dimensions and SHA-256 checksums in [`sha256.txt`](sha256.txt). JSON files alongside this report preserve the live AT-SPI tree rows and compositor window geometry used for the current-head review. No product code changed and no commit was made.
