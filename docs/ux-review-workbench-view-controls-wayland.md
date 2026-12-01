# Collapsible viewport controls, native Wayland review

## Environment

- Hyprland native Wayland, workspace 3, 3840×2160 display at scale 1.
- Rebuilt executable verified at `/home/nick/dev/fluxion/prototypes/workbench-ui/target/debug/electrocad-workbench-prototype`; only its test process (PID 244252) was launched and closed.
- Client sizes: 1000×700 and 1256×756.
- The review returned Hyprland to workspace 2. Chrome and Ghostty remained on their original workspaces and positions.

## Results

At 1000×700, the collapsed 112×30 px `View controls` button was readable and left the scene unobscured. Clicking it expanded the existing orientation triad and all six snap controls. Clicking the toggle and text inside the expanded panel left Battery selected, confirming that the overlay blocks picking through to the scene.

At 1256×756, both collapsed and expanded states fit the client viewport and all six snap controls remained visible. The collapsed state exposed more of the scene.

Keyboard interaction passed in both directions. Tab reached the toggle; Shift+Tab returned to Reset. Space collapsed the panel and Enter expanded it while retaining visible toggle focus. Forward Tab moved through `+X`, `−X`, `+Y`, `−Y`, `+Z`, `−Z`, then Run; reverse Shift+Tab returned through the same stops to Hide. Battery remained selected during these actions.

| Evidence | Screenshot |
|---|---|
| Collapsed, 1000×700 | [collapsed](ux-evidence/workbench-view-controls-wayland/collapsed-1000x700.png) |
| Expanded, 1000×700 | [expanded](ux-evidence/workbench-view-controls-wayland/expanded-1000x700.png) |
| Collapsed, 1256×756 | [collapsed wide](ux-evidence/workbench-view-controls-wayland/collapsed-1256x756.png) |
| Expanded, 1256×756 | [expanded wide](ux-evidence/workbench-view-controls-wayland/expanded-1256x756.png) |
| Keyboard reaches Run after six snap stops | [Run focus](ux-evidence/workbench-view-controls-wayland/focus-run.png) |
| Clicking the panel preserves Battery selection | [panel click](ux-evidence/workbench-view-controls-wayland/panel-click-preserves-selection.png) |

No additional usability issue was found in the tested paths. This review did not cover screen-reader speech, the viewport error banner, right-button pan, or dragging outside the viewport; those remain tracked under the broader P1 renderer/accessibility review.
