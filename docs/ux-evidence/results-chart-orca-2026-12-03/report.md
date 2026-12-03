# Results chart accessibility review — 2026-12-03

## Environment and method

Reviewed the workbench in native Hyprland 0.57.2 Wayland at scale 1 on a 3840×2160 display. The GPUI window was floating at 1000×700, then 1256×756; `xwayland=false`. Orca 51.2 ran from the isolated, user-local staged runtime. The project was not saved and no design property was edited.

I ran the one-hour demonstration through the focused Run button using AT-SPI `Component.GrabFocus` followed by Hyprland's keyboard `send_shortcut` Return. After the 3,600 s run completed with 3,600 reports, I focused the Results tab through `Component.GrabFocus` and used Hyprland Tab events for sequential navigation. I selected the Load hierarchy item to expose its resistance editor, then repeated the chart sequence at both window sizes. This selection changed the inspector context only; the design, retained reports, sample values, and energy ledger were not edited.

## Chart focus and narration — passed with a verbosity issue

At both sizes the Tab sequence reached **Current chart → Terminal/load chart → Wire temp chart** before the retained-sample controls. Orca's focus manager reported each chart panel, and each chart showed a visible focus border. At 1256×756 the chart row was initially offscreen after Results scrolling; `Component.GrabFocus` on Current chart returned true and revealed it, with the focus border visible. Screenshots `01-current-chart.png`, `02-terminal-load-chart.png`, `03-wire-temp-chart.png`, `05-wire-temp-chart-1256x756.png`, and `07-current-chart-scroll-reveal-1256x756.png` show the focus states.

Each chart exposed the data-derived summary expected for its role: 3,600 report samples, series names, units, simulation-time range, displayed time and value ranges, the min/max envelope rule, and the axis-padding rule. Wire temperature also identifies values as post-step. AT-SPI reported Role `39` (Orca presents it as `panel`), `Accessible` and `Component` interfaces, and `Component.GrabFocus` succeeded. The separate `Action` interface was not exposed; keyboard Tab was the verified navigation path.

Orca speaks the full chart summary **twice for a single focus event**. For example, focusing Current produces “Current chart Current chart. 3600 report samples…” followed by the same series, range, envelope, and padding description again. The descriptions are accurate, but repeated full-precision narration makes chart-to-chart exploration unnecessarily long. Keep the exact ranges available on demand while shortening the default focus speech.

## Sample and Load navigation finding

With the last sample selected (`Sample 3600 of 3600`), keyboard Tab from Previous moved to **Next retained simulation sample, unavailable**. Orca announced “button grayed,” and the focus manager moved onto it even though it was unavailable. AT-SPI reports a Button role (`43`), interfaces `Accessible`, `Action`, and `Component`, and state `0x42000800`; that state includes focusable/showing/visible bits but no Enabled/Sensitive bit. Tab then reached Load resistance after the Load hierarchy row had been selected.

The screenshot `06-disabled-next-focus-1256x756.png` shows the Next button without a distinct focus border while the Load resistance entry retains its cyan border. Investigate why the unavailable Next control still receives sequential keyboard focus and ensure its visible focus indication agrees with the screen-reader locus, or remove it from the Tab sequence while preserving its unavailable explanation through the accessible tree.

## Evidence and limits

- [Focused Orca speech excerpt](chart-speech-excerpt.txt) records pre-fix chart descriptions, focus transitions, and the sample/Load sequence.
- Screenshots record visible focus at both 1000×700 and 1256×756, including offscreen chart reveal and the unavailable Next control.
- Interaction used AT-SPI focus and synthetic Hyprland keyboard events. No physical keyboard or human-rated listening was used. `toolkit-accessibility` remained `true`; no host setting was changed.
- This report, its original screenshots, and its transcript capture the pre-fix build. The later [live retest](live-retest.md) supersedes the duplicated-speech and disabled-Next findings at 1000×700: concise chart focus speech and Next's final-sample Tab skip passed. It also found that the Current disclosure's expanded text and expanded/collapsed state are missing from the live AT-SPI tree, and the visible text was clipped in the captured Results scroll position. The original 1256×756 screenshots remain pre-fix. See the [source follow-up](source-follow-up.md) and [fresh Orca speech excerpt](chart-speech-excerpt-retest.txt).
