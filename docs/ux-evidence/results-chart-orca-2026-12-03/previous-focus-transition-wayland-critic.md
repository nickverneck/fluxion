# Previous focus recovery at the first retained sample — native Wayland critic

## Setup

Reviewed the current workbench on Hyprland 0.57.2, native Wayland
(`xwayland=false`), at scale 1 on a 3840×2160 display. The Hyprland client
window was resized to 1000×700 and 1256×756. A Run Until target of 2 s produced
two retained reports. At each size, I activated Previous from sample 2 and
checked the sample index, enabled state, focus state, and visible focus ring.
The initial sample was reached without modifying a design parameter or saving
a project.

AT-SPI `IsEnabled` was `false` before review and temporarily set to `true` so
the AccessKit tree could be inspected. GNOME's screen-reader preference and
toolkit accessibility were both `false`; all three values were restored to
their original settings after review. Orca was not running.

## Keyboard activation — passed at both sizes

At sample 2 of 2, AT-SPI `Component.GrabFocus` focused
`Previous retained simulation sample`. Hyprland's generated `RETURN` key
activated the focused button. At 1000×700 and 1256×756, the selected report
changed to `Sample 1 of 2 · t = 1 s`. Previous remained present as
`Previous retained simulation sample, unavailable`, retained the description
`Moves only the selected report sample.`, and omitted AT-SPI `ENABLED` and
`SENSITIVE` states. Focus moved to enabled Next, which displayed a visible
focus ring; Previous displayed none.

## AT-SPI Action.Click — passed at both sizes

At sample 2, I moved AT-SPI component focus to `Show exact sample values`, then
called Previous's AT-SPI `Action.Click`. At both window sizes the selected
report changed to sample 1, Previous was unavailable/disabled, and Next was
focused and enabled. The source review found that this AccessKit action first
focuses its invoked control, then the focus-recovery policy transfers focus to
Next when the action disables itself. The live result matched that behavior.

| Hyprland client size | Screenshot |
|---|---|
| 1000×700 | [45 — Previous focus recovery](45-previous-focus-transfer-1000x700.png) |
| 1256×756 | [46 — Previous focus recovery](46-previous-focus-transfer-1256x756.png) |

The screenshots show the settled first-sample state with Next visibly focused.
AT-SPI confirmed Previous's name, description, disabled state, and Next's
focused/enabled states after both activation paths.

## Limits and cleanup

The keyboard events were generated through Hyprland and accessibility actions
were invoked through AT-SPI; no physical keyboard or screen-reader speech was
tested. A mouse click was not injected: the available Hyprland Lua cursor
dispatcher supports cursor movement but no click, and no mouse-injection tool
was available in the session. Thus this review verifies the GPUI keyboard and
AccessKit action paths, not pointer activation. No project file was saved.

The app was closed after review. AT-SPI `IsEnabled` returned to `false`,
GNOME's screen-reader preference and toolkit accessibility remained `false`,
and Ghostty returned to its original tiled 3796×2116 layout. After the review
cleanup, the coordinator restored toolkit accessibility to its value at the
start of this work session (`true`).
