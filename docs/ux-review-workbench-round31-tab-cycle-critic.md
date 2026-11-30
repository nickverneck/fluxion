# Independent Tab-cycle and focus review — round 31

Date: 2026-11-30

## Scope and method

I independently exercised a fresh workbench as a native Wayland client under
Hyprland 0.57.2 (`xwayland=false`) on a 3840×2160 scale-1 display. Test windows
ran only on workspace 3 at client sizes 1000×700 and 1256×756. `wtype` sent
individual Tab and Shift+Tab events; a temporary evdev wheel device sent scroll
events over the Properties inspector. Existing clients on workspaces 1 and 2
were left in place.

No project was saved, no action key was sent, and the clipboard was not used.
The Run # status stayed blank. All test clients and temporary input devices
were closed; workspace 2 was restored.

## 1000×700 cycle

Starting from the visibly focused Battery TreeItem, 31 forward Tabs returned
to Battery and the 32nd reached Outbound. Starting from Battery, 31 Shift+Tabs
returned to Battery. The reverse-cycle start and end captures were
pixel-identical (zero changed pixels). The pinned Battery shortcut did not add
a Tab stop.

The focused internal-resistance Apply control at stop 19 is visible. Stops
20–23 are the Nominal voltage input, its Apply button, the cutoff input, and its
Apply button. None has a visible focus marker; captures for these four stops
are pixel-identical. Stop 24 shows visible focus on Project Name. After a
two-second wait, six wheel-down events over the inspector did not reveal the
lower voltage controls; the before/after captures were pixel-identical.

Evidence: [Battery start](ux-evidence/workbench-round31-tab-cycle-critic/00-battery-start-1000x700.png),
[forward stop 31](ux-evidence/workbench-round31-tab-cycle-critic/01-forward-31-battery-1000x700.png),
[stop 32](ux-evidence/workbench-round31-tab-cycle-critic/02-forward-32-outbound-1000x700.png),
[reverse start](ux-evidence/workbench-round31-tab-cycle-critic/03-reverse-start-battery-1000x700.png),
[reverse end](ux-evidence/workbench-round31-tab-cycle-critic/04-reverse-31-end-battery-1000x700.png),
[stop 19](ux-evidence/workbench-round31-tab-cycle-critic/05-step-19-resistance-apply-focus-1000x700.png),
[stop 20](ux-evidence/workbench-round31-tab-cycle-critic/06-step-20-nominal-input-no-focus-1000x700.png),
[stop 23 after waiting](ux-evidence/workbench-round31-tab-cycle-critic/07-step-23-cutoff-apply-no-focus-after-wait-1000x700.png),
[after wheel input](ux-evidence/workbench-round31-tab-cycle-critic/08-step-23-cutoff-apply-no-focus-after-wheel-1000x700.png),
and [stop 24](ux-evidence/workbench-round31-tab-cycle-critic/09-step-24-project-name-focus-1000x700.png).

## 1256×756 focus and cycle result

Stops 20 and 21 visibly focus the Nominal voltage input and Apply button, but
the row sits against the inspector's lower clip. Stops 22 and 23 target the
cutoff input and Apply button; neither control nor a focus marker is visible.
Six wheel-down events over the inspector, after a two-second wait at stop 23,
did not reveal the lower controls; before and after captures were
pixel-identical. The control mapping matches the explicit tab indices in
[`main.rs`](../prototypes/workbench-ui/src/main.rs#L6176) (37–40).

I did not independently verify the 1256×756 cycle boundary. The first attempt
started from a Battery row whose keyboard-focus state was not visually clear.
For an anchored retry, a fresh launch showed the gold Battery focus marker;
after 30 Tabs the Library tab had a visible focus outline. Following the next
Tab event, the client was absent at capture time and workspace 3 had no client.
The process had exited, but no exit code was available; `write_stdin` reported
an unknown process ID. A search of the user journal and `coredumpctl` showed no
matching entry. This documents the observed sequence without attributing a
cause.

Evidence: [ambiguous initial focus](ux-evidence/workbench-round31-tab-cycle-critic/10-battery-selected-start-focus-ambiguous-1256x756.png),
[first attempt, stop 31](ux-evidence/workbench-round31-tab-cycle-critic/11-forward-31-battery-selected-focus-unconfirmed-1256x756.png),
[first attempt, stop 32](ux-evidence/workbench-round31-tab-cycle-critic/12-forward-32-project-name-focus-1256x756.png),
[first attempt after one reverse Tab](ux-evidence/workbench-round31-tab-cycle-critic/13-after-one-shift-tab-from-step-32-1256x756.png),
[after 31 reverse Tabs](ux-evidence/workbench-round31-tab-cycle-critic/14-after-31-reverse-tabs-1256x756.png),
[stop 20](ux-evidence/workbench-round31-tab-cycle-critic/15-step-20-nominal-input-focus-1256x756.png),
[stop 21](ux-evidence/workbench-round31-tab-cycle-critic/16-step-21-nominal-apply-focus-1256x756.png),
[stop 22](ux-evidence/workbench-round31-tab-cycle-critic/17-step-22-cutoff-input-no-focus-1256x756.png),
[stop 23 before wheel input](ux-evidence/workbench-round31-tab-cycle-critic/18-step-23-cutoff-apply-before-wheel-1256x756.png),
[after wheel input](ux-evidence/workbench-round31-tab-cycle-critic/18-step-23-cutoff-apply-no-focus-after-wheel-1256x756.png),
[anchored Library focus after 30 Tabs](ux-evidence/workbench-round31-tab-cycle-critic/19-wide-library-focus-after-30-tabs-1256x756.png),
[fresh Battery focus](ux-evidence/workbench-round31-tab-cycle-critic/21-anchored-start-battery-focus-1256x756.png),
and [the capture after the next Tab](ux-evidence/workbench-round31-tab-cycle-critic/20-wide-capture-after-next-tab-1256x756.png).

The 1256×756 wrap should be repeated from a clearly visible Battery focus
after item 34 restores focus visibility. No separate backlog item is needed:
item 34 should cover the clipped controls, inspector reveal/scroll behavior,
and an anchored wide-size cycle check.
