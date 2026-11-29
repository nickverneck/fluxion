# Role selection UX review — native Wayland

Date: 2026-11-29  
Compositor: Hyprland 0.57.2  
Display: 3840×2160 at scale 1  
Workbench client area: 3796×2116 px  
Surface: native Wayland (`xwayland=false`)

## Checks

Selected each row in the workbench hierarchy and checked the selected row, the
property inspector, and the highlighted object in the illustrative 3D scene.

| Selection | Inspector / scene result | Evidence |
|---|---|---|
| Battery | Battery summary and battery body/terminals highlight | [Battery](ux-evidence/role-ids-wayland/battery-selected.png) |
| Outbound wire | Outbound conductor summary and route highlight | [Outbound](ux-evidence/role-ids-wayland/outbound-selected.png) |
| Return wire | Return conductor summary and route highlight independently | [Return](ux-evidence/role-ids-wayland/return-selected.png) |
| Load | Load summary and resistor highlight | [Load](ux-evidence/role-ids-wayland/load-selected.png) |

All four selections updated together. The two conductor roles selected and
highlighted separately. No visible UX defect was found. The project values were
not edited.

This review covers hierarchy selection only. The prototype has no geometry
picking. Compact-window, high-DPI, and screen-reader behavior were not tested
in this pass.
