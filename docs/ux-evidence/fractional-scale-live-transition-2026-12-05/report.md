# Native Wayland live fractional-scale transition

**Result:** Passed the live 1× → 1.25× → 1× compositor transition while the ElectroCAD Workbench remained open. Hyprland 0.57.2 did not accept its legacy `hyprctl keyword monitor` request (`unknown request`); the current Lua runtime API changed the scale successfully and was restored successfully. No persistent monitor configuration was edited.

## Environment and method

The test used the current debug Workbench from `target/workbench-ui/debug/electrocad-workbench-prototype`, launched on Hyprland 0.57.2 as a native Wayland client (`xwayland=false`). The app window was on workspace 1. Screenshots are `grim` captures without the cursor. The test did not save a project or run a simulation; input was limited to selecting the two conductors in the hierarchy.

The legacy command and exact response are in [legacy-keyword-attempt.txt](legacy-keyword-attempt.txt). The successful ephemeral calls were:

```sh
hyprctl eval 'hl.monitor({output="HDMI-A-1",mode="3840x2160@30",position="0x0",scale=1.25})'
hyprctl eval 'hl.monitor({output="HDMI-A-1",mode="3840x2160@30",position="0x0",scale=1})'
```

Both returned `ok`. No Hyprland config file was changed.

## Geometry and rendering

| Stage | Output scale and logical extent | Workbench client geometry (logical) | `grim` client crop (PNG pixels) | Observation |
|---|---|---|---|---|
| Baseline | 1×, 3840×2160 | 1000×700 at (100,100) | 1000×700 | Viewport rendered before transition. |
| Live scale change | 1.25×, 3072×1728 | 1000×700 at (100,100) | 1250×875 | Client logical size and origin stayed unchanged; UI and viewport remained rendered. |
| Resized while at 1.25× | 1.25×, 3072×1728 | 1256×756 at (100,100) after correction | 1570×945 | Viewport rendered at the larger logical size. |
| Restored while app remained open | 1×, 3840×2160 | 1256×756 at (100,100) | 1256×756 | UI and viewport rendered after restoring scale. |

At 1.25×, Hyprland preserved the window center during the size change and temporarily reported origin `(-28,72)`. That setup geometry is preserved only in [clients-scale-1_25-1256x756-before-origin-correction.json](clients-scale-1_25-1256x756-before-origin-correction.json), explicitly labeled as pre-correction metadata. The window was moved to `(100,100)` before capturing the final 1256×756 screenshots; their matching client snapshot is `clients-scale-1_25-1256x756.json`.

The reported PNG dimensions are the compositor screenshot-crop dimensions and match logical crop × monitor scale. They do not independently measure the GPUI/wgpu surface's internal buffer allocation or prove general fractional-DPI correctness.

## Input check

After the live scale change at 1.25× and 1000×700, synthetic Hyprland pointer input selected **Outbound wire**. The inspector title and viewport conductor highlight changed in [scale-1_25-1000x700-after-selection.png](scale-1_25-1000x700-after-selection.png).

At 1.25× and 1256×756, a second synthetic click selected **Return wire** and updated the inspector and highlighted route in [scale-1_25-1256x756-after-selection.png](scale-1_25-1256x756-after-selection.png). The exact cursor/button dispatches and timestamps are in [input-log.txt](input-log.txt). These checks verify hierarchy selection and its viewport update; they do not test 3D mesh picking or physical mouse input.

## Restore and cleanup

After the restored-scale capture, the Workbench was stopped. The final state matches the baseline: HDMI-A-1 at 3840×2160@30 and scale 1, workspace 1 active, only the original Ghostty client present, and cursor at `(970,1080)`. The final monitor/client/workspace/cursor snapshots and desktop capture are named `*-after-cleanup`. The app exited after SIGTERM; its stdout log was empty. No project save occurred.

## Evidence index

- `scale-1-initial-1000x700.png`: scale-1 baseline.
- `scale-1_25-1000x700.png` and `scale-1_25-1000x700-after-selection.png`: live 1.25× frame and selection result.
- `scale-1_25-1256x756.png` and `scale-1_25-1256x756-after-selection.png`: resized 1.25× frames after origin correction.
- `scale-1-restored-open-1256x756.png`: scale-1 frame with app still open.
- `desktop-after-cleanup.png`: post-cleanup desktop.
- `monitor-*.json`, `clients-*.json`, `active-workspace-*.json`, `workspaces-*.json`, and `cursor-*.txt`: compositor state snapshots.
- `transition-log.txt`, `input-log.txt`, `environment.txt`, and `workbench.stdout.log`: method, input, runtime, and app log.
- `sha256-manifest.txt`: SHA-256 for all other files in this evidence directory.
