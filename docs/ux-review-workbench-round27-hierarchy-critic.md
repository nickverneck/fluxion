# Independent UX critique — hierarchy overflow, round 27

## Verdict

The short-layout discoverability change passed the independent interaction checks at 1000×700 and 1256×756. In both, the pinned hierarchy heading and keyboard instructions remain visible, and the Battery action selects Battery and reveals its row after Outbound has been selected. At 1256×1000, all four roles fit and the overflow-only cue and Battery action are absent. I found no blocking UX issue in this scope.

## Checks

The prototype ran as a native Wayland client (`xwayland=false`) under Hyprland 0.57.2 on workspace 3. Screenshots are client-area captures. The pre-existing clients on workspaces 1 and 2 were not moved or closed; the project was not saved and the clipboard was not accessed.

- **1000×700:** The initial view shows the pinned “Hierarchy / 4 roles” header, “Scroll for roles” cue, Battery action, and Tab/arrow/Enter/Space hint. Battery and Outbound are visible; lower roles require scrolling. Tab focused Outbound, then Enter selected it and the inspector showed “Outbound wire.” A pointer click on the pinned Battery action changed the inspector to Battery and restored the Battery row. See [initial](ux-evidence/workbench-round27-ux-critic/01-1000x700-initial.png), [Outbound focused by Tab](ux-evidence/workbench-round27-ux-critic/02-1000x700-outbound-tab-focus.png), [keyboard-selected Outbound](ux-evidence/workbench-round27-ux-critic/04-1000x700-outbound-keyboard.png), and [Battery selected by pointer](ux-evidence/workbench-round27-ux-critic/05-1000x700-battery-pointer.png).
- **1256×756:** The compact Project controls leave a useful tree viewport. Battery and Outbound fit, with Return partly visible. Pointer selection showed Outbound in the inspector; the pinned Battery action then selected Battery and brought its row fully into view. The header and instructions stayed visible. See [initial](ux-evidence/workbench-round27-ux-critic/06-1256x756-initial.png), [Outbound selected](ux-evidence/workbench-round27-ux-critic/07-1256x756-outbound-pointer.png), and [Battery selected](ux-evidence/workbench-round27-ux-critic/08-1256x756-battery-pointer.png).
- **1256×1000:** All four roles fit. The hierarchy title and keyboard hint remain, while “Scroll for roles” and the Battery shortcut are hidden. See [tall regression](ux-evidence/workbench-round27-ux-critic/10-1256x1000-regression.png).
- After clicking the pointer-only Battery action at 1256×756, one Tab focused the Project Name field; the shortcut did not add a sequential Tab stop. See [Tab after pointer action](ux-evidence/workbench-round27-ux-critic/09-1256x756-tab-from-shortcut.png). The tree remains the keyboard route for selecting roles.

Pointer clicks came from a temporary uinput mouse that Hyprland enumerated. Selection transitions were confirmed by the inspector title as well as the selected tree row. The app and temporary pointer were closed after the pass; workspace 2 was restored and workspace 3 is empty.

## Limits and follow-ups

- **P2 validation follow-up:** Repeat hierarchy scrolling with a physical mouse or trackpad at 1000×700 and 1256×756. Confirm the four roles are reachable, the pinned header remains stationary, and wheel input over the tree does not scroll or zoom the viewport. This pass did not validate wheel movement; the implementation report records that synthetic evdev and wlr virtual-pointer input also failed on a known-scrollable Properties control. If physical scrolling does not work, add a visible scrollbar or explicit scroll controls before treating the cue as sufficient.
- **P1 #11 accessibility follow-up:** Include the new Battery shortcut in the existing assistive-technology review. It has an accessible button name/description but is `tab_index(-1)` and intended as a pointer shortcut; verify screen-reader discovery/activation while preserving the hierarchy's established Tab order.
- Library/Design switching and the hierarchy arrow-key route were not independently validated in this pass. The existing implementation report and helper tests cover those paths; a later end-to-end pass should include them.
