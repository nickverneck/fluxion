# Full Tab-cycle and focus-visibility audit — round 31

Date: 2026-11-30

## Scope and method

I audited the complete sequential Tab cycle and its reverse on the rebuilt prototype as a native Wayland client under Hyprland 0.57.2 (`xwayland=false`) at 1000×700 and 1256×756. A temporary uinput keyboard sent individual Tab and Shift+Tab key events. Screenshots were captured after each forward stop at 1000×700; the 1256×756 pass captured the boundaries and focus-visibility gap. No project was saved and no action key was sent.

## Cycle results

Starting on the Battery TreeItem, the 31 forward Tab transitions are:

1. Outbound
2. Return
3. Load
4. Fit scene
5. Reset view
6–11. Camera snap controls (+X, −X, +Y, −Y, +Z, −Z)
12. Run 1 hour
13. Target time
14. Run Until
15. Single Step
16–23. Battery capacity/input Apply, internal resistance/input Apply, nominal voltage/input Apply, and cutoff voltage/input Apply
24–27. Project Name, Save, Open, and Path
28. Commands
29–30. Design and Library tabs
31. Battery again

At both sizes, the 31st Tab returned focus to Battery and the 32nd moved to Outbound. From Battery, 31 Shift+Tabs also returned to Battery. The reverse start and end screenshots were pixel-identical at both sizes (zero changed pixels). Tab alone did not run, save, open, or otherwise activate a control; the Run # status remained blank. The pinned Battery shortcut did not add a sequential stop.

## Focus-visibility finding

Focus was not visible at several consecutive Battery editor stops:

- At 1000×700, steps 20–23 showed no visible focus indicator anywhere in the window. Those four captures were pixel-identical; Project Name showed focus again at step 24.
- At 1256×756, steps 20 and 21 visibly focused the Nominal voltage input and its Apply button. Steps 22 and 23 had no visible focus indicator; focus appeared on Project Name at step 24.

The step mapping to nominal/cutoff input and Apply controls follows the prototype's explicit Tab indices; the evidence establishes the missing visible focus, not the internal FocusHandle for those unseen states. Backlog item 34 tracks keeping each focused Battery voltage editor in view at both sizes.

## Evidence

- [Initial Battery focus at 1000×700](ux-evidence/workbench-round31-tab-cycle/00-initial.png)
- [Forward stops 1–16, labeled contact sheet](ux-evidence/workbench-round31-tab-cycle/forward-cycle-01-16-1000x700.png)
- [Forward stops 17–31, labeled contact sheet](ux-evidence/workbench-round31-tab-cycle/forward-cycle-17-31-1000x700.png)
- [1000×700 invisible-focus steps 20–23](ux-evidence/workbench-round31-tab-cycle/forward-20.png), [21](ux-evidence/workbench-round31-tab-cycle/forward-21.png), [22](ux-evidence/workbench-round31-tab-cycle/forward-22.png), and [23](ux-evidence/workbench-round31-tab-cycle/forward-23.png)
- [1000×700 Battery at forward wrap](ux-evidence/workbench-round31-tab-cycle/forward-31.png), [Outbound after wrap](ux-evidence/workbench-round31-tab-cycle/forward-32.png), and [reverse-cycle start](ux-evidence/workbench-round31-tab-cycle/reverse-start-battery.png) / [end](ux-evidence/workbench-round31-tab-cycle/reverse-31.png)
- [1256×756 initial focus](ux-evidence/workbench-round31-tab-cycle/00-initial-1256x756.png)
- [1256×756 Nominal voltage input](ux-evidence/workbench-round31-tab-cycle/forward-20-1256x756.png) and [Apply](ux-evidence/workbench-round31-tab-cycle/forward-21-1256x756.png); the unmarked [Cutoff input stop](ux-evidence/workbench-round31-tab-cycle/forward-22-1256x756.png) and [Apply stop](ux-evidence/workbench-round31-tab-cycle/forward-23-1256x756.png)
- [1256×756 Battery at forward wrap](ux-evidence/workbench-round31-tab-cycle/forward-31-1256x756.png), [Outbound after wrap](ux-evidence/workbench-round31-tab-cycle/forward-32-1256x756.png), and [reverse-cycle start](ux-evidence/workbench-round31-tab-cycle/reverse-start-battery-1256x756.png) / [end](ux-evidence/workbench-round31-tab-cycle/reverse-31-1256x756.png)

## Independent critic cross-check

The independent critic confirmed the full Tab and reverse cycles at 1000×700,
and independently confirmed the lower-editor visibility gap at both sizes. It
could not verify the 1256×756 wrap from a stable visible-focus anchor: a fresh
run showed Battery focus at launch and Library focus after 30 Tabs; after the
next Tab event, the workbench client was absent from the next capture. No exit
code or matching user-journal/coredump entry was available, so the critic did
not attribute a cause. Recheck the wide boundary after [backlog item 34](backlog.md)
restores visible focus; details are in the [independent critic report](ux-review-workbench-round31-tab-cycle-critic.md)
and [its evidence](ux-evidence/workbench-round31-tab-cycle-critic/).

## Limitations and cleanup

This audit used a scale-1 Wayland display and synthetic keyboard input. It does not cover screen-reader announcements, high-DPI transitions, or physical pointer/trackpad behavior. The focus-visibility gap is recorded separately from the successful cycle-wrap result. The test client and uinput keyboard were closed and removed, workspace 2 was restored, and existing clients on workspaces 1 and 2 were left intact.
