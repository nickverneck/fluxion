# Sample inspector follow-up — native Wayland and AT-SPI, 2026-12-03

## Setup

Validated the final follow-up build under Hyprland 0.57.2 on native Wayland
(`xwayland=false`, HDMI-A-1 3840×2160, scale 1). The workbench was tested at
1000×700 and 1256×756. AT-SPI was temporarily enabled via
`org.a11y.Status.IsEnabled`; it will be restored after closing the app. No
project file was saved.

## Offscreen AT-SPI activation

`Run 1 hour` completed with 3600 retained reports. At 1000×700, the Results
panel started at the top with the sample inspector below the viewport. I invoked
AT-SPI `Action.Click` on `Previous retained simulation sample` before focusing
it. The call returned true, the sample changed exactly once from
`Sample 3600 of 3600 · t = 3600 s` to
`Sample 3599 of 3600 · t = 3599 s`, and the inspector scrolled into view with a
visible focus outline. After returning Results to the top, AT-SPI `Action.Click`
on the offscreen Next control advanced exactly once back to sample 3600 and
revealed the inspector.

At 1256×756, I returned Results to the top, called `Component.GrabFocus` on
Previous, then activated it. Focus returned true and the sample moved once from
3600 to 3599; Next moved it once back to 3600. At the final report, Next
omitted AT-SPI Enabled/Sensitive states. This verifies both direct offscreen
activation at 1000×700 and the focus-then-activate path at 1256×756.

The selected sample's accessible name is the concise position and time. Its
Accessible description preserves the exact shortest-round-trip `f64` values;
for sample 3599 these were current `1.9915955384195454 A`, terminal voltage
`47.84067235692643 V`, load voltage `47.79829292206909 V`, and both
post-step conductor temperatures `25.327233609873584 °C`. The visible 8-digit
values were current `1.9915955 A`, terminal `47.840672 V`, load `47.798293 V`,
and temperatures `25.327234 °C`. They fit on one line at both sizes without
clipping. The source critic report from the prior pass includes the chart
summaries and keyboard Enter/Space test; this follow-up specifically retested
AT-SPI activation and compact values.

## Evidence

- [1000×700 after offscreen Previous](followup-offscreen-prev-1000x700.png)
- [1000×700 after offscreen Next](followup-offscreen-next-1000x700.png)
- [1256×756 sample inspector](followup-offscreen-prev-1256x756.png)
- [Earlier complete Results review](wayland-critic.md)

## Cleanup

The workbench was closed without saving, AT-SPI was restored to disabled and
read back as false, the floating workbench client was removed, and the prior
single tiled Ghostty window remained. No `electrocad.json` project file was
created.
