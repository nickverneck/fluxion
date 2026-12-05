# Fresh Workbench UX Critique

Date: 2026-12-05 (America/New_York)

## Scope and setup

I launched the current prototype with `./prototypes/workbench-ui/run.sh` in Hyprland 0.57.2 on Wayland, HDMI-A-1 3840×2160 at scale 1 and 30 Hz. The native client reported `xwayland=false`. The window was moved to workspace 3 at `(100,100)` and checked at 1000×700 and 1256×756. Pointer input used Hyprland Lua virtual-pointer events; no physical pointer was available. The default 48 V demo was used.

I selected Outbound and Return, switched Design/Library, scrolled the Properties and Results panels, and ran a disposable Run Until target of 3 seconds. The run reached `t = 3.000 s` with three samples and displayed results/ledger data. I did not edit design parameters, save the project, or save simulation output.

## Findings

### P2 — Properties inspector loses the selected object's heading when scrolled

At both tested sizes, scrolling the Properties panel moves the selection heading and description out of view along with its contents. The issue persists after selecting another object: at 1000×700, Return is selected in the hierarchy while the inspector remains scrolled to material/size properties without a visible `Return wire` heading. At 1256×756, switching Library back to Design likewise leaves the selected-object title out of view. The hierarchy still marks the selected row, so the model selection is not ambiguous across the whole window, but the inspector is harder to use as a standalone property editor and loses context while editing lower fields.

**Recommendation:** keep the selected component name pinned above the scrollable inspector body, or reset the inspector to its top when selection changes. Preserve the scroll position during focus-only movement within the same object.

**Acceptance check:** for Battery, both wires, and Load at 1000×700 and 1256×756, scroll the inspector to its lower fields, select another role, and confirm the new role heading remains visible while all fields remain reachable.

Evidence: [1000×700 scrolled Properties](03-properties-down-1000x700.png), [1256×756 Design after Library](06-design-1256x756.png), and [1000×700 Return selected with scrolled inspector](14-return-selected-after-results-1000x700.png).

### P2 — Native Wayland window has no application ID or title

The live Hyprland client record has empty `class`, `title`, `initialClass`, and `initialTitle` fields. This makes the Workbench indistinguishable from an unnamed client in compositor window lists and weakens workspace/task switching when multiple engineering windows are open. The in-app header does show ElectroCAD and the project name; the issue is OS-level identity.

**Recommendation:** set a stable Wayland application ID (for example, `com.electrocad.workbench`) and a useful native title (for example, `ElectroCAD — 48 V discharge bench`).

**Acceptance check:** Hyprland reports the stable app ID and project-aware title on startup and after opening/renaming a project; verify native Wayland and X11 if both remain supported.

Evidence: [native client record](client-native-wayland.json).

## Positive observations

- The viewport labels the demo scene `NOT TO SCALE` and `NO FIELD DATA`; this clearly separates illustrative geometry from computed fields.
- Library's `More below · scroll or Tab` cue is visible at both sizes; the demo Battery card remains readable at 1256×756.
- After a 3 s run, the Results view shows sample count, time, plots, exact values, ledger transfers, and numerical residual; `NO LIMIT` / `EXPLICIT, NO DEFAULT` tolerance labeling makes the current tolerance policy visible.
- The hierarchy selection and inspector values stayed synchronized when switching between Outbound and Return.

## Limits and cleanup

This was a short visual/pointer walkthrough, not an AT-SPI or physical-input review. It does not validate engineering accuracy. One temporary 3 s simulation was run in memory; no design edits or files were saved.

The app was closed. Cleanup verification shows workspace 1 active, only the original Ghostty client, cursor `(1561,782)`, HDMI-A-1 at 3840×2160@30 and scale 1. See `monitor-after.json`, `clients-after.tsv`, and `cursor-after.txt`.
