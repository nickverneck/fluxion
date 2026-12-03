# Workbench full UX critic — 2026-12-03

## Scope and setup

Reviewed the native Wayland workbench on Hyprland 0.57.2 at 1000×700 and 1256×756, at scale 1. The application was native Wayland (`xwayland=false`). The task covered startup, Design/Library, hierarchy selection, battery/wire/load properties, a 2 s Run Until, Results charts and exact details, retained-sample boundaries, and return to Design. No project was saved and no design property was edited. Only the simulation target and view/selection/navigation state changed.

Baseline desktop state: Ghostty tiled at `[22,22]`, 3796×2116. Before testing, AT-SPI was disabled, GNOME screen-reader preference was false, toolkit accessibility was true, and Orca was not running. AT-SPI was enabled for inspection. No speech or audible output was evaluated.

Interactions were issued through AT-SPI and generated Hyprland keyboard actions. They are not evidence of physical keyboard, pointer, mouse, or touchscreen behavior.

## Walkthrough

- Startup and return to Design rendered without blocking at both sizes. The viewport was explicitly labeled as a preview and “NOT TO SCALE”; the wide view also stated that it contained no field data.
- Design/Library tabs, role links, material summaries, and Copy refs controls were accessible by name. Sequential Tab navigation through Library reached Aluminum and scrolled its details into view. Selecting Outbound and Load updated selected hierarchy state and the Properties inspector consistently. The Battery editor showed capacity, internal resistance, nominal voltage, and cutoff; the Outbound editor showed AWG, length, initial temperature, shared ambient temperature/convection, and material selection. Values remained unchanged.
- Run Until completed at exactly 2.000 s with two retained reports. Results showed Current, Terminal/load, and Wire temperature charts. Each chart’s expanded exact-data Paragraph and sample-values details exposed full descriptive text; the chart axis descriptions were readable after revealing the panel. The dashboard reported 1.992 A, 47.841 V, 99.99% SOC, approximately 25 °C wire temperatures, and a residual of about −1.943e−14 J. These are observations from the app’s stated lumped model, not independent validation of physical accuracy.
- At both sizes, Previous from sample 2 reached sample 1 and moved focus to the enabled Next control with a visible focus ring. From sample 1, activating Next reached sample 2 but left focus and the visible ring on Next after it became disabled/unavailable in AT-SPI. Previous remained enabled. This is the primary actionable issue.
- The Project Name field visually clips at 1000×700: the visible text ends at `48 V discharg` with no ellipsis, while its AT-SPI Text contains `48 V discharge bench`. At 1256×756 it uses an ellipsis, and the full name remains available in AT-SPI and the project header. This is a lower-priority compact layout/readability improvement.

## Evidence

- [Startup at 1000×700](00-start-1000x700.png), [Library at 1000×700](01-library-1000x700.png), [selected Outbound properties](03-outbound-properties-scroll-1000x700.png), and [Results chart details](06-current-details-1000x700.png).
- [First retained sample at 1000×700](07-first-sample-1000x700.png) and [last sample with focus still on disabled Next](08-last-sample-1000x700.png).
- [Wide Design view](10-wide-design-1256x756.png), [Load selected](12-load-selected-1256x756.png), [Battery properties](13-battery-properties-1256x756.png), and [Results](14-results-top-1256x756.png).
- [First retained sample at 1256×756](15-first-sample-1256x756.png), [last sample with focus still on disabled Next](16-last-sample-1256x756.png), [wire chart details](17-wire-details-1256x756.png), and [terminal/load chart details](18-terminal-details-1256x756.png).
- [Library after keyboard traversal to Aluminum](21-library-tab-through-aluminum-1256x756.png) and [return to Design at 1000×700](09-return-design-1000x700.png).

## Findings and limits

1. **P1 candidate — focus recovery at the final sample.** When Next is activated at sample 1, selection advances to sample 2, but focus remains on the now-disabled Next control. At both sizes AT-SPI reports it unavailable and omits Enabled/Sensitive, while the visible focus ring stays on it. Move focus to enabled Previous when Next becomes disabled, mirroring the recovery behavior for Previous at the first sample. Verify visual focus and AT-SPI focused/disabled states at both sizes for keyboard activation and AT-SPI Action.Click.
2. **P2 candidate — compact project-name truncation.** At 1000×700, the editable name appears cut mid-word without an ellipsis. Use an explicit truncation treatment or adjust the compact field so users can inspect the full name by focus/editing. Verify the full name remains accessible and editable at both sizes.

The requested 2 s run and both sample boundaries were checked at both sizes. No project edits/saves occurred. This session did not test X11, fractional scaling, physical input, Orca speech, or longer simulation durations. Chart text was inspected through the accessible tree and visible screenshots; no audible-output claim is made.

## Cleanup

Closed the workbench without saving. Restored AT-SPI `IsEnabled=false`; GNOME `screen-reader-enabled=false`; toolkit accessibility `true`. Restored the original Ghostty tiled layout at `[22,22]`, 3796×2116. No Orca process was present. The app remained at the tested 2 s result only in its discarded process memory; the project on disk was not changed.
