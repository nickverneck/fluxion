# Independent task-based workbench UX critique — round 33

Date: 2026-11-30

## Result

The keyboard task flow passed at native Wayland scale 1. Tab reached Outbound
with a visible focus outline; a real uinput Enter selected Return and updated
the inspector and viewport. Shift+Tab reached the Library tab, Enter opened
Library, and Tab reached a visible library role. No file was saved and no
unintended command ran.

Left/Right navigation through the Copper/Aluminum radio group passed at
1000×700 and 1256×756. Each arrow moved keyboard focus and the selected
material together, and both end points wrapped. The inspector profile and
status followed the selected material; the final selection was Copper. This
closes the missing wide-window arrow-path check at scale 1, but does not cover
high-DPI transitions or X11.

The command palette opened with Ctrl+Shift+P, filtered to the single “Run 1
hour” command without dispatching the initially highlighted Save action, and
ran only after Enter. The built-in one-hour model produced a visible
asynchronous Running state and then completed at 3600 s. The completed 1000×700
view showed the charts, summary metrics, and status without clipping.

## Findings and follow-up tasks

1. **Focused controls can be clipped after inspector resize.** Starting with
   the compact wire inspector scrolled to its material editor, resizing from
   1000×700 to 1256×756 left the material radio row against the top clip. The
   focused border was partly clipped while Left/Right navigation continued to
   work. Preserve/reveal the focused control after resize and verify both
   directions at 1000×700 and 1256×756. Evidence: [wide radio state](ux-evidence/workbench-round33-workbench-critic/27-radio-step-1-1256x756.png)
   and [compact state](ux-evidence/workbench-round33-workbench-critic/21-radio-step-1-1000x700.png).
2. **Cancel remains enabled after a completed run.** The completed screen
   shows Pause and Resume disabled but Cancel enabled, although the action
   description says it discards an active or paused session. Disable Cancel
   once the session has completed/stopped, or clarify the operation and its
   accessible name/description if it is meant to clear a completed session.
   I did not activate Cancel after completion because it might discard the
   result; whether it clears, no-ops, or otherwise changes the completed
   session is unverified.
   Evidence: [completed 1000×700](ux-evidence/workbench-round33-workbench-critic/35-complete-1000x700.png)
   and [running 1256×756](ux-evidence/workbench-round33-workbench-critic/33-immediate-run-state-1256x756.png).

Unavailable controls are visibly dimmed. The command palette gives explicit
reasons for unavailable Pause, Resume, and Cancel actions before a run. This
review did not include an active screen reader or inspect the live AT-SPI tree.
A subsequent private-session tree inspection verified Button roles and the
AccessKit Disabled mapping after the adapter backport; see the
[round-33 AT-SPI report](ux-review-workbench-round33-atspi-tree.md). Orca speech
and AT-SPI action delivery remain unverified; see the
[AT-SPI investigation](accessibility-atspi-investigation.md).

## Evidence and method

I used the current worktree prototype through `prototypes/workbench-ui/run.sh`
on Hyprland 0.57.2, native Wayland, monitor scale 1. Real Linux uinput key
events were sent individually. The test window ran only on workspace 3 at
1000×700 and 1256×756. I closed only my test client, restored workspace 2,
confirmed the workspace 1/2 clients remained present, and did not save project
state.

Key captures: [initial wide view](ux-evidence/workbench-round33-workbench-critic/00-start-1256x756.png),
[focus on Outbound](ux-evidence/workbench-round33-workbench-critic/01-tab-1256x756.png),
[Return selected by Enter](ux-evidence/workbench-round33-workbench-critic/04-enter-uinput-1256x756.png),
[Library view](ux-evidence/workbench-round33-workbench-critic/06-library-selected-1256x756.png),
[command palette](ux-evidence/workbench-round33-workbench-critic/31-command-palette-1256x756.png),
[filtered Run command](ux-evidence/workbench-round33-workbench-critic/32-run-command-filter-1256x756.png),
and [completed compact view](ux-evidence/workbench-round33-workbench-critic/35-complete-1000x700.png).

Full radio sequences are captured in [1000×700 evidence](ux-evidence/workbench-round33-workbench-critic/)
(`21`–`25-radio-step-*-1000x700.png`) and [1256×756 evidence](ux-evidence/workbench-round33-workbench-critic/)
(`27`–`30-radio-step-*-1256x756.png`). This was a UX review, not a numerical
validation run; the built-in run used only to examine control state and status.

## Round-34 follow-up status

The completed-run Cancel finding is addressed in the [round-34 implementation report](ux-review-workbench-round34-cancel-terminal.md): the simulation bar and command palette now disable Cancel after target completion, cutoff, or another stopped session, while retaining it for active or resumable paused sessions. The result snapshot is preserved. Automated tests cover the policy; no claim is made here about a fresh live visual retest.

The focused-radio resize finding remains open as backlog item 35. Round-34's prepared resize captures did not contain the material radio, so a same-control before/after resize reproduction was not verified and no fix is claimed. The separate wide-window arrow-navigation gap is closed by this critic's verified Left/Right and wrap sequences at both 1000×700 and 1256×756.

The AT-SPI follow-up was completed after this critique: the [round-33 tree report](ux-review-workbench-round33-atspi-tree.md) verifies the private tree's button roles and disabled-state mapping after a prototype-local adapter backport. Orca speech and AT-SPI action delivery remain unverified.
