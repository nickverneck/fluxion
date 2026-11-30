# Independent Battery shortcut focus critique — round 30

Date: 2026-11-30

## Scope and method

I independently rebuilt and exercised the prototype as a native Wayland client
under Hyprland at client sizes 1000×700 and 1256×756. I used a temporary
uinput keyboard and pointer because physical input devices were unavailable.
The test client ran on workspace 3. Existing clients on workspaces 1 and 2 were
left in place. I did not save a project or use the clipboard.

## Result

The round-29 focus-continuity issue is fixed at both sizes. Starting with
Outbound selected and visibly focused, clicking the pinned Battery shortcut
selects Battery, updates the inspector to Battery, and leaves the Battery tree
row visibly focused with its gold marker. Tab then moves focus to Outbound
while Battery remains selected. Shift+Tab returns to Battery, and another
Shift+Tab moves to the Library tab. This confirms the shortcut itself is not
an extra sequential Tab stop.

The transition was predictable and the marker remained visible after pointer
activation. At 1000×700, moving focus back to Outbound scrolls Battery above the
tree viewport while the inspector continues to show Battery; the focused row
remains visible. At 1256×756, the same transitions worked with the wider
hierarchy. I found no new actionable usability issue in this sequence.

Evidence:

- 1000×700: [Outbound selected and focused](ux-evidence/workbench-round30-focus-critic/01-outbound-selected-focused-1000x700.png), [Battery shortcut leaves Battery focused](ux-evidence/workbench-round30-focus-critic/02-battery-shortcut-focus-1000x700.png), [Tab to Outbound with Battery selected](ux-evidence/workbench-round30-focus-critic/03-tab-to-outbound-battery-selected-1000x700.png), [Shift+Tab to Battery](ux-evidence/workbench-round30-focus-critic/04-shift-tab-to-battery-1000x700.png), and [Shift+Tab to Library](ux-evidence/workbench-round30-focus-critic/05-shift-tab-to-library-1000x700.png).
- 1256×756: [Outbound selected and focused](ux-evidence/workbench-round30-focus-critic/06-outbound-selected-focused-1256x756.png), [Battery shortcut leaves Battery focused](ux-evidence/workbench-round30-focus-critic/07-battery-shortcut-focus-1256x756.png), [Tab to Outbound with Battery selected](ux-evidence/workbench-round30-focus-critic/08-tab-to-outbound-battery-selected-1256x756.png), [Shift+Tab to Battery](ux-evidence/workbench-round30-focus-critic/09-shift-tab-to-battery-1256x756.png), and [Shift+Tab to Library](ux-evidence/workbench-round30-focus-critic/10-shift-tab-to-library-1256x756.png).

This check does not cover full Tab-cycle wrap, screen-reader behavior, high-DPI
transitions, or physical pointer/trackpad input. The known hierarchy wheel
input limitation remains tracked separately under P2 #15.

## Cleanup

The test client and temporary uinput device were closed and workspace 2 was
restored. Workspaces 1 and 2 and their existing clients remain present.
