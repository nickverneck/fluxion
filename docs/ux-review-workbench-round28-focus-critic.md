# Independent Wayland focus check — round 28

Date: 2026-11-30

## Setup

Ran the rebuilt `electrocad-workbench-prototype` on Hyprland as a native Wayland client (`xwayland=false`) on workspace 3, sized to 1000×700. Workspaces 1 and 2 were left in place. No project was saved and the clipboard was not used.

## Observed key sequence

The initial visible focus ring was on the Battery TreeItem. The real-key path was:

1. Startup: Battery TreeItem — [initial](ux-evidence/workbench-round28-focus-critic/00-initial.png)
2. Tab: Outbound wire — [01](ux-evidence/workbench-round28-focus-critic/01-tab-outbound.png)
3. Tab: Return wire — [02](ux-evidence/workbench-round28-focus-critic/02-tab-return.png)
4. Tab: Load — [03](ux-evidence/workbench-round28-focus-critic/03-tab-load.png)
5. Tab: Fit scene — [04](ux-evidence/workbench-round28-focus-critic/04-tab-fit-scene.png)
6. Shift+Tab: Load — [05](ux-evidence/workbench-round28-focus-critic/05-shift-tab-load.png)
7. Shift+Tab: Return wire — [06](ux-evidence/workbench-round28-focus-critic/06-shift-tab-return.png)

The pinned Battery shortcut stayed visible in the hierarchy header and did not show a focus ring in any captured state. The row sequence entered the tree at Battery and exited toward Fit scene; reverse traversal from Fit scene returned to the tree.

The tree-to-viewport boundary was observed in both directions (Load → Fit scene and Fit scene → Load). The preceding-stop boundary from Battery and a full Tab-cycle wrap were not tested. Since the shortcut's index is negative, the untested reverse boundary from Battery is the important remaining live path; no claim is made here that the screenshots alone prove exclusion from every sequential traversal path.

## Source accessibility check and limits

In `prototypes/workbench-ui/src/main.rs`, the pinned action applies `.tab_index(HIERARCHY_BATTERY_SHORTCUT_TAB_INDEX)` followed by `.tab_stop(HIERARCHY_BATTERY_SHORTCUT_IS_TAB_STOP)`, with constants `-1` and `false`. It retains AccessKit role `Button`, name “Select Battery”, description “Pointer shortcut to select Battery without scrolling. The hierarchy rows remain available below.”, and its click handler. This is a source inspection only: no screen reader or live AT-SPI tree/action was used, so announcement and accessible-action behavior remain unverified.

## Cleanup

Closed the prototype without saving and restored workspace 2 as active. The independent screenshots are in [the evidence directory](ux-evidence/workbench-round28-focus-critic/).
