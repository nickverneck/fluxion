# Workbench Round 26: Tab Transition Critic

**Date:** 2026-11-29<br>
**Environment:** Hyprland native Wayland, 1000×700 client window<br>
**Run:** `./prototypes/workbench-ui/run.sh`

## Result

The P1 #32 focus-transition correction passed the requested live keyboard path with Return wire selected. Tab from Design focused Library without a hierarchy focus ring. The next Tab focused Battery, with a visible ring, while Return remained selected in the inspector.

Tab then moved the hierarchy ring through Outbound wire, Return wire, and Load. Leaving the hierarchy moved focus to Fit scene and cleared the hierarchy ring; Return retained only its selection styling.

After activating Library, Tab moved through the Battery and Outbound wire links. Shift+Tab returned to Battery and then to the Library tab. No stale hierarchy ring appeared in the Library view, and the Library links scrolled into view when focused.

## Evidence

- [Return selected before the focus route](ux-evidence/workbench-round26-tab-transition-critic/03-return.png)
- [Design tab focused](ux-evidence/workbench-round26-tab-transition-critic/07-design-tab.png)
- [Design → Library: no hierarchy ring](ux-evidence/workbench-round26-tab-transition-critic/08-design-to-library.png)
- [Library → Battery: hierarchy ring visible](ux-evidence/workbench-round26-tab-transition-critic/09-library-to-battery.png)
- [Return role reached during tree traversal](ux-evidence/workbench-round26-tab-transition-critic/11-tree-return.png)
- [Tree exit clears the ring](ux-evidence/workbench-round26-tab-transition-critic/13-tree-exit.png)
- [Library view active](ux-evidence/workbench-round26-tab-transition-critic/17-library-view.png)
- [Library Battery link focused](ux-evidence/workbench-round26-tab-transition-critic/18-library-first-tab.png)
- [Library Outbound wire link focused](ux-evidence/workbench-round26-tab-transition-critic/21-library-outbound.png)
- [Shift+Tab returns to the Library tab](ux-evidence/workbench-round26-tab-transition-critic/23-library-back-tab.png)

## Cleanup

The app was closed, workspace 2 was restored, and the test client left workspace 3. Existing clients were left running. The test used keyboard input only and did not touch the clipboard. No source, README, or backlog files were changed.
