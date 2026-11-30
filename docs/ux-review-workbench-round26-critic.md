# Independent hierarchy UX critique — round 26

**Date:** 2026-11-29<br>
**Compositor:** Hyprland 0.57.2, native Wayland (`xwayland=false`)<br>
**Independently inspected client sizes:** 1000×700 and 1256×756

## Scope and results

I launched a fresh workbench instance on isolated workspace 3 after the implementation instance had closed. At 1000×700, Tab moved focus from Battery through Outbound, Return, and Load, and each focused row stayed visible. Clicking Outbound with the pointer updated the Properties panel and kept its row visible. After resizing to 1256×756, the selected Outbound row remained visible; Tab then brought Return and Load into view. Ctrl+Shift+P opened Commands and cleared the hierarchy focus ring while the palette was open; Escape restored focus to Load.

**P1 #32 passes in this independent spot check.** I found no blocker in the compact and wide-short hierarchy paths. The implementation evidence also covers the selected Load resize path, clipped Battery click, Return Library→Design path, and 1256×1000/1000×700 regressions; see [keyboard traversal at 1000×700](ux-evidence/workbench-round26-hierarchy/compact-tab-outbound-focus.png), [Return focus](ux-evidence/workbench-round26-hierarchy/compact-tab-return-focus.png), [Load focus](ux-evidence/workbench-round26-hierarchy/compact-tab-load-focus.png), [Load after compact→wide resize](ux-evidence/workbench-round26-hierarchy/wide-short-load-after-resize.png), [clipped Battery before click](ux-evidence/workbench-round26-hierarchy/wide-short-battery-before-pointer-click.png), [Battery fully visible after click](ux-evidence/workbench-round26-hierarchy/wide-short-battery-pointer-selected.png), [Return after Library→Design](ux-evidence/workbench-round26-hierarchy/wide-short-return-after-library.png), [1256×1000](ux-evidence/workbench-round26-hierarchy/wide-tall-1256x1000.png), [1000×700](ux-evidence/workbench-round26-hierarchy/compact-after-resize-1000x700.png), and [Commands focus-ring clearing](ux-evidence/workbench-round26-hierarchy/wide-short-commands-clears-ring.png).

## Follow-up: make hierarchy overflow discoverable

When the selected row is brought into view, the narrow Design panel can show only one role at 1256×756; at 1000×700, Battery can be above the visible rows. In the inspected states, no scrollbar or scroll-position cue was visible, and the hierarchy title/navigation hint could scroll out of view with the content. Keyboard traversal works, but a pointer-only user has little indication that more roles are available above or below the visible row.

**Proposed P2 task:** Make overflowing hierarchy discoverable at 1000×700 and 1256×756. Keep a hierarchy title and overflow cue visible while rows scroll, using a scrollbar, row count, or explicit “scroll for more” label. Keep keyboard instructions visible or otherwise persistently available.

Acceptance checklist:

- At both sizes, the visible panel communicates that the hierarchy contains more rows than currently shown and indicates how to reveal them.
- Pointer-only users can discover and select Battery, Outbound, Return, and Load from any current selection.
- Scrolling and selecting a partly clipped row reveal the complete selected card without hiding the overflow cue.
- Keyboard instructions remain visible or accessible while the hierarchy overflows.

## Cleanup and limits

I made no source or project changes. I closed only my reviewer instance, restored workspace 2, and verified that the original Chrome windows (PID 1687) remained there and workspace 3 was empty. This was a focused hierarchy review, not a broader accessibility or screen-reader audit. The linked screenshots are from the shared round-26 implementation evidence folder; my temporary reviewer captures were not added to the repository.
