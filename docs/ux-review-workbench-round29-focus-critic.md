# Independent hierarchy focus distinction critique — round 29

Date: 2026-11-30

## Scope and method

I independently rebuilt and exercised the current prototype as a native Wayland
window under Hyprland at client sizes 1000×700 and 1256×756. The window ran on
workspace 3; existing clients on workspaces 1 and 2 were left in place. Pointer,
wheel, and keyboard actions used a temporary uinput device. No physical mouse or
trackpad was available. I did not save a project or use the clipboard.

## Focus and selection states

At both sizes, pointer-selected Battery has the teal selected row treatment
without the gold focus bar. Keyboard-focused Battery keeps the teal selection
and adds the gold bar. This is clear at a glance: the role-color dot remains
inside the row, while the focus bar is a separate narrow marker at the left
edge. Tab from Battery to Outbound keeps Battery selected in the inspector and
gives Outbound a blue outline/tint plus the gold focus bar.

At 1000×700, moving focus to Outbound scrolls Battery's row above the visible
tree area; the inspector continues to say Battery. At 1256×756, the same
keyboard focus transition also scrolls the tree. A synthetic wheel-up over the
hierarchy brought Battery and Outbound into view together without changing
selection or focus. The focus bar remained visible. This confirms the distinction
and tree interaction, but does not replace the still-open physical
wheel/trackpad check.

## Finding: shortcut activation loses visible focus continuity

At both window sizes I repeated this sequence:

1. Pointer-select Outbound in the hierarchy; the inspector identifies Outbound.
2. Click the pinned Battery shortcut; the inspector and selection change to
   Battery, but no hierarchy row retains a visible focus bar.
3. Press Tab; focus jumps to the Project Name input instead of continuing at a
   hierarchy row. Battery remains selected.

The result is consistent at 1000×700 and 1256×756. Selection itself is correct,
but keyboard focus has no visible location after the pointer action and the next
Tab starts at the first form control. This makes it unclear where keyboard
navigation will continue. Backlog item 33 tracks deciding and validating a
coherent post-shortcut focus destination; no implementation change was made in
this critique.

## Evidence

- 1000×700: [pointer-selected Battery](ux-evidence/workbench-round29-focus-critic/05-pointer-selected-battery-no-hierarchy-focus-1000x700.png), [keyboard-focused Battery](ux-evidence/workbench-round29-focus-critic/08-keyboard-focused-battery-1000x700.png), and [Outbound focused while Battery stays selected](ux-evidence/workbench-round29-focus-critic/09-keyboard-focused-outbound-battery-selected-1000x700.png).
- 1256×756: [pointer-selected Battery](ux-evidence/workbench-round29-focus-critic/13-pointer-selected-battery-no-focus-1256x756.png), [keyboard-focused Battery](ux-evidence/workbench-round29-focus-critic/18-keyboard-focused-battery-1256x756.png), [Outbound focused with Battery scrolled above the tree](ux-evidence/workbench-round29-focus-critic/19-keyboard-focused-outbound-battery-selected-1256x756.png), and [both rows visible after wheel-up](ux-evidence/workbench-round29-focus-critic/20-wheel-up-test-1256x756.png).
- Shortcut focus sequence: [pointer-selected Outbound](ux-evidence/workbench-round29-focus-critic/26-pointer-selected-outbound-before-shortcut-1000x700.png), [Battery selected by shortcut](ux-evidence/workbench-round29-focus-critic/27-shortcut-selects-battery-after-outbound-1000x700.png), and [Tab lands on Project Name](ux-evidence/workbench-round29-focus-critic/28-tab-after-shortcut-changed-selection-1000x700.png) at 1000×700; the same sequence at 1256×756 is captured in [29](ux-evidence/workbench-round29-focus-critic/29-pointer-selected-outbound-1256x756.png), [30](ux-evidence/workbench-round29-focus-critic/30-shortcut-selects-battery-after-outbound-1256x756.png), and [31](ux-evidence/workbench-round29-focus-critic/31-tab-after-shortcut-changed-selection-1256x756.png).

Orca/AT-SPI behavior, physical wheel input, high-DPI transitions, and full
Tab-cycle wrap were not tested. This review makes no screen-reader support
claim.

## Cleanup

The test window and temporary uinput device were closed, and workspace 2 was
restored. Workspaces 1 and 2 and their existing clients were left intact.
