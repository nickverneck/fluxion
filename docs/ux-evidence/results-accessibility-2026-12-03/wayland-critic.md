# Results accessibility — native Wayland critic, 2026-12-03

## Setup

Tested the rebuilt workbench on Hyprland 0.57.2 using native Wayland
(`xwayland=false`) on HDMI-A-1 at 3840×2160, scale 1. The floating client was
checked at exactly 1000×700 and 1256×756. I temporarily enabled the existing
AT-SPI bus, invoked application actions through its exported interfaces, and
restored `org.a11y.Status.IsEnabled=false` after closing the app. No project
file was present before the test; no project was saved.

## One-hour run and chart summaries

`Run 1 hour` completed at 3600.000 s and retained 3600 reports in about seven
seconds of wall time. The AT-SPI tree exposed exactly three chart panels and
one selected-sample panel; it did not create a node for every report. Each
chart panel exposed its series, units, data time range, displayed axes, report
count, and rendering behavior:

- Current: Circuit current; 3600 report samples; 1–3600 s; displayed Y range
  1.8920156510643846–2.0911776344583757 A.
- Terminal/load: Battery terminal and Load; 3600 report samples; 1–3600 s;
  displayed Y range 47.79617395032622–47.8427913286693 V.
- Wire temperature: Outbound · Cu AWG12 and Return · Cu AWG12; 3600 report
  samples; 1–3600 s; displayed Y range
  24.985586203025107–25.343502534011748 °C. The description identifies these
  as post-step conductor temperatures.

All three descriptions say that more than 512 samples render as a min/max
envelope of actual report samples while every report remains retained. They
also distinguish the actual data time range from the displayed axis bounds,
including the single-time ±0.5 s expansion, and describe the chart's 5% Y
padding rule and the near-constant 1-unit scale floor. The visible chart label
uses `Y*`; its explanation is fully visible at 1256×756. At 1000×700 the
second line of that explanation is below the initial viewport fold, while all
three charts and their units/legends remain visible.

## Selected-sample inspection and navigation

The shared sample panel initially selected report 3600 and exposed values from
that retained `StepReport`:

- Time: 3600 s; current: 1.9915955384195454 A.
- Battery terminal voltage: 47.84067235692643 V; load voltage:
  47.79829292206909 V.
- Outbound and Return end-of-step temperatures: 25.327233609875993 °C each.

Previous changed the selection from report 3600 to 3599 and updated the
displayed time and values. At report 3600, Next omitted AT-SPI Enabled and
Sensitive states; after 3599 Previous actions reached report 1, Previous
omitted those states and Next remained enabled. Report 1 exposed time 1 s,
current 1.9915977471032151 A, terminal voltage 47.84067218023174 V, load
voltage 47.79834593047716 V, and both post-step temperatures
25.001855127160862 °C. At report 1801, both controls were enabled; Next
advanced to report 1802 with updated values.

The inspector uses round-trip `f64` text, so the values are exact enough to
reproduce the underlying binary64 values. They remain unclipped at both tested
sizes, but wrap across two or more lines at 1000×700. At 1256×756, the current,
terminal, and temperature values fit more compactly; the load voltage wraps.
The focus outline and both navigation buttons remain visible after the sample
anchor scrolls the inspector into view.

One interaction limit: an AT-SPI `DoAction` on the Previous button while the
sample panel was below the Results viewport returned success but did not
change the sample. `Component.GrabFocus` on that button scrolled the inspector
into view; the subsequent `DoAction` changed the report as expected. This
focus-and-reveal path worked at both sizes.

## Keyboard and focus check

With the Load item selected in the hierarchy, I focused the Results tab and
used Hyprland's `send_shortcut` dispatcher to send keyboard events at both
window sizes. The forward Tab sequence was Results → Previous sample → Next
sample → Load resistance; Shift+Tab returned through Next and Previous. Enter
on Next advanced report 1801 to 1802, and Space on Previous returned to 1801.
The visible focus outline followed the sample buttons, and focusing either
button revealed the shared inspector.

`Atspi.generate_keyboard_event` reported success but did not move focus in this
session. Hyprland's shortcut injection did move focus and activate the
controls. This does not establish behavior from a physical keyboard. Orca is
not installed, so screen-reader speech and announcement timing remain
unverified.

## Follow-up tasks

1. Keep the visual sample values compact at 1000×700 while preserving a
   full-precision AT-SPI value or copy/export path. The current exact decimal
   strings wrap and are harder to scan; test a shorter display format with a
   separately inspectable exact value.
2. Ensure a screen-reader activation of an offscreen Previous/Next control
   either reveals and updates the inspector or clearly requires focus before
   activation. The live AT-SPI `DoAction` call returned true without changing
   the sample until `GrabFocus` revealed the control.
3. Complete an Orca task-based review when a screen reader is available,
   including announcements as Previous/Next changes the live sample summary.

## Evidence and cleanup

- [1000×700 Results charts](results-top-1000x700.png)
- [1000×700 selected-sample inspector](results-sample-focused-1000x700.png)
- [1256×756 Results charts](results-top-1256x756.png)
- [1256×756 selected-sample inspector](results-sample-focused-1256x756.png)
- [1256×756 Load resistance focus](results-load-focus-1256x756.png)

After the review, the app was closed without saving, the workbench window was
removed, and the existing Ghostty tiled layout remained. The AT-SPI property
was read back as `false`, and no `electrocad.json` was created.
