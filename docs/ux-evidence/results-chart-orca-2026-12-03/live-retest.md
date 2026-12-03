# Results chart accessibility — live Orca retest

## Environment and method

Retested the freshly built workbench on native Hyprland 0.57.2 Wayland at scale 1 on a 3840×2160 display. The floating app window was 1000×700. Orca 51.2 and the AT-SPI tree were active. Orca's debug log emitted `SPEECH OUTPUT` entries even though its staged Speech Dispatcher could not connect; this is logged speech output, not evidence that a person could hear the speech. No human-audibility claim is made. `toolkit-accessibility` was `true` before and after the review.

The default one-hour model ran through keyboard-style Return injected by Hyprland's `hl.dsp.send_shortcut` after AT-SPI `Component.GrabFocus` focused Run 1 hour. The run completed at 3,600 s with 3,600 reports. Results and chart navigation used Hyprland Tab events; Previous was activated with Return. No AT-SPI `Action.DoAction` was used. Selecting Load changed only the inspector context. No design value or project file was edited or saved.

## Concise chart speech and focus — passed at 1000×700

From the selected Results view, Tab reached Current, Terminal/load, and Wire temp chart Groups in order. Each showed a visible focus border and produced one concise Orca `SPEECH OUTPUT` utterance on focus, without repeating the full description:

- Current: `Current chart, Circuit current, 3600 reports, 1–3600 s, displayed Y range: 1.89–2.09 A`
- Terminal/load: `Terminal/load chart, Battery terminal, Load, 3600 reports, 1–3600 s, displayed Y range: 47.8–47.84 V`
- Wire temp: `Wire temp chart, Outbound · Cu AWG12, Return · Cu AWG12, 3600 reports, 1–3600 s, displayed Y range: 24.99–25.34 °C`

The concise summary carries the series, count, data-time range, displayed Y range, and units. It says `reports` for the 3,600 report samples. These new live results supersede the speech findings in the historical [pre-fix report](report.md); that report's original screenshots and transcript remain pre-fix evidence. The previous 1256×756 screenshots are also pre-fix; this retest did not repeat the wide-size case.

## Exact-details disclosure — live accessibility failure

At 1000×700, keyboard Return on **Show exact data details for Current chart** changed the live AT-SPI button name to **Hide exact data details for Current chart**, and the detailed paragraph became visible in the card. The live AT-SPI tree did not expose the details paragraph: the Current chart Group had only the disclosure Button as its accessible child, and a recursive search found no `Data time range` or `min/max envelope` text. The button also had no AT-SPI `EXPANDED` or `COLLAPSED` state and no attributes, so the source's `aria-expanded` change was not observable in this runtime tree. Orca announced the button but did not announce the full paragraph.

The visible paragraph began `Current chart. 3600 report samples. Series: Circuit current. Data time range: 1–3600 s. Displayed time axis: 1–3600 s. Displayed Y…` and was cut off by the Results viewport at `Displayed Y` in the captured view. This establishes clipping in that scroll position; this retest did not try scrolling the remaining text into view. Only Current details was activated. Terminal/load and Wire temp details, their full text, and their `aria-expanded` states remain unverified.

This leaves the exact ranges, min/max-envelope explanation, axis-padding rule, and wire-temperature post-step semantics unavailable through the observed screen-reader tree. Keep expanded detail accessibility open for implementation and retest.

## Retained-sample navigation — passed at 1000×700

At the last sample, AT-SPI exposed Next as `Next retained simulation sample, unavailable`; its state omitted Enabled and Sensitive, while its accessible description remained present. After focusing Previous, keyboard Tab skipped disabled Next and focused the Load resistance entry. The Load entry showed the focus outline; disabled Next did not receive sequential focus.

Shift+Tab returned to Previous. Keyboard Return changed the sample from 3,600 to 3,599; AT-SPI then exposed Next without `unavailable` and with Enabled, Sensitive, and Focusable states. Tab from Previous focused Next and displayed its focus ring. Orca announced the retained 3,599 sample and its exact value details. Screenshots [14](14-disabled-next-skipped-to-load-workbench.png) and [15](15-enabled-next-focus-workbench.png) show the two focus states.

## Evidence and limits

- [Focused Orca speech excerpt](chart-speech-excerpt-retest.txt) contains the concise chart utterances and sample/navigation speech from this run.
- [Current chart focus](09-current-focus-workbench.png), [Terminal/load focus](10-terminal-focus-workbench.png), [Wire temp focus](11-wire-temp-focus-workbench.png), and [expanded Current details](12-current-details-expanded-workbench.png) show the 1000×700 chart states.
- [Disabled Next skipped to Load](14-disabled-next-skipped-to-load-workbench.png) and [enabled Next at sample 3,599](15-enabled-next-focus-workbench.png) show the boundary transition.
- The debug transcript records Orca speech-generation output only. It does not establish audible playback, human intelligibility, or physical-keyboard behavior.
- The Current disclosure and disabled/enabled Next boundary were verified at 1000×700 only. The two other detail disclosures and 1256×756 remain unverified.

## Follow-up disclosure review

The Current disclosure finding above is superseded by the fresh [disclosure-fix live review](disclosure-fix-live-review.md): the expanded paragraph is now exposed to AT-SPI as a full named Paragraph node, and the button's accessible name reports `expanded`/`collapsed`. All three paragraphs were inspected at 1000×700 and 1256×756. Orca generated full detail speech for Current at both sizes, Terminal/load at 1256×756, and Wire temp at 1000×700; full Wire-temp speech did not recur in the 1256×756 re-expansion. A standard Expanded/Collapsed state bit is still absent. At 1000×700 the paragraph start appears automatically, but one Results-down step is required to see the end; the complete text is available through the accessible paragraph and scroll controls. The follow-up review also records focus and scroll screenshots plus the debug speech excerpt. It does not claim audible playback.
