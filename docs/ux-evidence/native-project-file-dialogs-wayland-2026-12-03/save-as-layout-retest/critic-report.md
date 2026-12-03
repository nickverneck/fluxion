# Save As action layout — live Wayland retest

Date: 2026-12-03

## Setup

The workbench was launched from the current source with
`./prototypes/workbench-ui/run.sh` in Hyprland 0.57.2 on HDMI-A-1, 3840×2160,
scale 1. The app used native Wayland (`xwayland=false`). Its floating client
was resized to exactly 1000×700 and 1256×756 logical pixels. AT-SPI was
disabled before the check, temporarily enabled for live accessibility
inspection, and set back to `org.a11y.Status.IsEnabled=false` afterward.

This review used AT-SPI Component focus/actions and Hyprland's synthetic
shortcut dispatcher. It did not use physical keyboard or pointer input. Orca
was not used.

## Layout

At both sizes, Save and Save As occupy the first row, with Open on its own
full-width row beneath them. The “Save As” text stays inside its button border;
the enlarged row captures show no overlap with Save or Open. The `New` project
status and Path toggle remain visible below the actions.

- [1000×700 full view](final-1000x700.png)
- [1000×700 action row, enlarged 4×](final-1000x700-actions-4x.png)
- [1256×756 full view](final-1256x756.png)
- [1256×756 action row, enlarged 4×](final-1256x756-actions-4x.png)

## Accessibility and focus

At both sizes, AT-SPI exposed `Save project as` as an enabled Button with one
`click` action. Its component extents were 71×29 logical pixels at 1000×700
and 102×29 at 1256×756. Component focus produced a visible focus ring in the
captures.

After setting focus to Project name through AT-SPI Component, one synthetic
Tab at a time produced this AT-SPI `FOCUSED` state sequence at both sizes:

`Project name → Save project → Save project as → Open project → Show project path → Open command palette`

The screenshot strips preserve the focused Project controls at each step:
[1000×700](tab-sequence-1000.png) and [1256×756](tab-sequence-1256.png).
The focused Save As state is also captured directly at
[1000×700](focused-save-as-1000x700.png) and
[1256×756](focused-save-as-1256x756.png).

## Save As activation and cancellation

With Save As focused at 1000×700, a synthetic Return opened the native GTK
portal “Save File” chooser (`xdg-desktop-portal-gtk`, 1900×1060). Escape closed
the chooser, returned to ElectroCAD, kept focus on Save As, and exposed the
AT-SPI status `Save As canceled · current project unchanged`. The visible
status was shortened to fit the Project panel; the AT-SPI name contained the
full message. See [Save File chooser](save-chooser-1000x700.png) and
[cancellation status](cancel-status-1256x756.png).

After expanding the Path field following cancellation, its AT-SPI Text value
was `electrocad.json`. The project name remained `48 V discharge bench` and
the project stayed in its initial New state. This live session had no
simulation results, so live result retention was not applicable; the
GPUI test-support cases verify results remain unchanged on cancellation and
failed Save As. No project was saved and no `electrocad.json` file was
created.

## Result

The two-row layout resolves the prior Save As text overlap at both acceptance
sizes. The visible action has a clear label, button semantics, focus ring,
keyboard traversal, native Save chooser activation, and cancellation feedback.
The P2 Project dialog discoverability/layout follow-up can be marked complete
for these Wayland scale-1 sizes.

This pass does not establish X11, fractional scale, physical-input, Orca
speech, overwrite confirmation, or portal-backend failure behavior. The pinned
GPUI Open prompt still has no JSON file filter.

## Cleanup

The workbench was closed; the original Ghostty window was restored as the only
tiled client on workspace 1. AT-SPI was confirmed disabled, no dialog remained
open, and no project artifact was created. The temporary keyboard interaction
used Hyprland's shortcut dispatcher and did not leave a persistent setting.
