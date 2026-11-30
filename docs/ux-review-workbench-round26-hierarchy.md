# Workbench hierarchy visibility — round 26

## Result

P1 #32 is resolved for the tested desktop sizes. On native Wayland under Hyprland 0.57.2 (`xwayland=false`), all four fixed roles—Battery, Outbound, Return, and Load—remain selectable in the Design hierarchy. At 1256×756, scrolling exposes rows that do not fit at once, and keyboard focus or pointer selection brings its row into view. At 1256×1000, all four rows fit together.

## Cause and change

The Design content and hierarchy rows were allowed to shrink inside a fixed-height sidebar scroll panel. In the wide layout, a flexible spacer also competed with the tree and footer for height. At the short size this reduced the rows to clipped text/dash fragments. The Design content and tree rows now keep their natural height, the spacer is removed, and the existing sidebar scroll panel handles overflow. A per-role scroll anchor reveals the selected row after window resize, Library→Design return, keyboard focus movement, and pointer selection. The pointer handler is covered too, so selecting a partly clipped row exposes its full card.

The visible keyboard focus state is kept separate from model selection. It clears when focus leaves the hierarchy through Commands, pointer activity, switching away from Design, or a Tab boundary, so the focus ring does not remain on an unfocused row.

A final focus-order review caught and fixed a separate marker mismatch at the sidebar tabs: Tab from Design goes to the Library tab, not the selected hierarchy row. Tab from the unselected Library tab while Design is active enters Battery, the first hierarchy stop. The independent [tab-transition UX pass](ux-review-workbench-round26-tab-transition-critic.md) confirmed that path with Return still selected, full tree traversal and exit, and normal Library-link traversal. The follow-up UI suite passes 93 tests, including a helper test for the sidebar-to-tree target mapping.

## Native Wayland checks

- Started at 1000×700, traversed Battery→Outbound→Return→Load by real Tab input, activated Load, and resized to 1256×756. The selected Load card stayed fully visible.
- At 1256×756, real wheel and pointer input reached all four roles. Clicking Battery while its row was partly clipped scrolled it into view with the full selected card visible. Outbound, Return, and Load were also selected by pointer.
- Selected Return, switched to Library and back to Design, and confirmed Return remained selected and fully visible.
- Opened Commands with Ctrl+Shift+P while the Load focus override was active; the hierarchy ring cleared. Tab past Load also cleared the local ring while retaining the selected role.
- Resized to 1256×1000; all four rows were visible together. Resized back to 1000×700 with Return selected; the full Return row remained visible and the other roles remained reachable by scrolling and keyboard.

The screenshots are in [the round-26 evidence folder](ux-evidence/workbench-round26-hierarchy/): [compact Outbound](ux-evidence/workbench-round26-hierarchy/compact-tab-outbound-focus.png), [compact Return](ux-evidence/workbench-round26-hierarchy/compact-tab-return-focus.png), [compact Load](ux-evidence/workbench-round26-hierarchy/compact-tab-load-focus.png), [selected Load after compact-to-wide resize](ux-evidence/workbench-round26-hierarchy/wide-short-load-after-resize.png), [Commands clears the focus ring](ux-evidence/workbench-round26-hierarchy/wide-short-commands-clears-ring.png), [clipped Battery before click](ux-evidence/workbench-round26-hierarchy/wide-short-battery-before-pointer-click.png), [Battery fully visible after pointer selection](ux-evidence/workbench-round26-hierarchy/wide-short-battery-pointer-selected.png), [Outbound pointer selection](ux-evidence/workbench-round26-hierarchy/wide-short-outbound-pointer-selected.png), [Return after Library→Design](ux-evidence/workbench-round26-hierarchy/wide-short-return-after-library.png), [1256×1000 regression](ux-evidence/workbench-round26-hierarchy/wide-tall-1256x1000.png), and [1000×700 regression](ux-evidence/workbench-round26-hierarchy/compact-after-resize-1000x700.png). The final focus-route screenshots are in the [tab-transition critic evidence folder](ux-evidence/workbench-round26-tab-transition-critic/).

The layout fix preserves the fixed four-role project model and current selection semantics. The independent UX critic found a separate discoverability issue: at 1256×756 only one row is apparent and the hierarchy title/navigation hint can scroll out of view, so mouse-only users may not realize more roles are available. This is tracked as P2 #14: keep a persistent hierarchy label/scroll cue and keyboard instructions visible during overflow. Broader screen-reader, high-DPI, and accessibility workflow checks remain under P1 #11.
