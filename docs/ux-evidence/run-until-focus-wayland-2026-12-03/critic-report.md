# Run Until keyboard focus on native Wayland

## First retest

P1 #41 stayed open after this retest. The 3 s reproduction recovered focus and keyboard traversal at 1000×700. At 1256×756, leaving Pause and then returning to it during a run still caused frame-only focus when the worker stopped. [Original reproduction](../post-compact-workbench-critic-2026-12-03/critic-report.md#run-until-drops-keyboard-focus)

I built and launched the first candidate through `./prototypes/workbench-ui/run.sh` on Hyprland 0.57.2 at scale 1, with `xwayland=false` and AT-SPI2 2.62.2. I used AT-SPI to focus controls and set the time value, and Hyprland-generated Return, Tab, and Shift+Tab to activate and traverse. The Load resistance and battery capacity edits used the normal property controls, with generated input and AT-SPI Click to apply them. The screenshots show the client area. This pass used synthetic input throughout.

## 1000×700

With the built-in design's Load set to 12 Ω in memory, I entered 3 s and pressed generated Return on focused **Run Until**. On completion at 3.000 s, **Run Until** became unavailable and **Results** took focus. Tab moved to the **Current** chart, and Shift+Tab returned to **Results**. Each destination had a visible focus ring and AT-SPI exposed it as `Focused`, `Focusable`, `Enabled`, `Sensitive`, `Visible`, and `Showing`. [Before activation](01-compact-run-until-focus.png) · [Results focus](02-compact-complete-results-focus.png) · [Tab](03-compact-complete-tab.png) · [Shift+Tab](04-compact-complete-shift-tab.png)

## 1256×756

I kept the 12 Ω load and temporarily changed the battery from 20 Ah to 1,000 Ah in memory to keep the worker active without immediately hitting the SOC cutoff. I used 300,000 s for the first run, then extended the retained session for subsequent checks.

| Sequence | Observed focus |
| --- | --- |
| Run Until, then Tab and Shift+Tab while active | **Pause** took focus on activation. Tab moved to **Cancel**, and Shift+Tab brought focus back to **Pause**. Both controls were enabled with visible focus rings. [Pause](05-wide-active-pause-focus.png) · [Tab](06-wide-active-tab.png) · [Shift+Tab](07-wide-active-shift-tab.png) |
| Request target-time focus while active | The time field was labeled unavailable and lacked `Focusable`. AT-SPI's GrabFocus returned true, and **Pause** remained focused. [After request](08-wide-active-target-focus-request.png) |
| Run Until, Tab to Cancel, Shift+Tab to Pause, then Return | The worker paused at 328,096 s toward the 550,000 s target. **Resume** was available, and the AT-SPI frame alone held focus. Tab and Shift+Tab left focus on the frame, with screenshots byte-identical to the paused capture. [Paused after traversal](09-wide-paused-after-traversal.png) |
| Run Until, then Return on automatically focused Pause | The worker paused at 329,283 s toward 575,000 s. **Resume** took focus and showed a focus ring. [Resume focus](12-wide-paused-direct-resume-focus.png) |
| Run Until, then move focus to Library | A GrabFocus request moved focus to the enabled **Library** tab while the worker was active. **Library** retained AT-SPI focus and its visible ring after the worker completed at 350,000 s. [Active](13-wide-active-user-library-focus.png) · [Complete](14-wide-complete-user-library-focus-preserved.png) |
| Keep Pause focused through completion | At 370,000 s, **Results** took focus and Tab entered the **Current** chart. The first Shift+Tab moved the chart into the upper visible position and left focus on the chart. [Results](15-wide-complete-direct-results-focus.png) · [Tab](16-wide-complete-direct-tab.png) · [Shift+Tab](17-wide-complete-direct-shift-tab.png) |
| Tab to Cancel, Shift+Tab back to Pause, then wait | **Pause** regained visible focus while the worker was active. After completion at 390,000 s, only the AT-SPI frame remained focused. [Pause before completion](18-wide-active-pause-focus-after-traversal.png) · [Frame-only focus](19-wide-complete-frame-focus-after-traversal.png) |
| Leave Cancel focused through completion | When the worker completed at 410,000 s, **Cancel** became unavailable and frame-only focus persisted through Tab and Shift+Tab. Those captures were byte-identical to the completion capture. [Cancel focus](20-wide-active-cancel-focus.png) · [Frame-only focus](21-wide-complete-cancel-unavailable-frame-focus.png) |

The regression can be reproduced with only keyboard traversal after the initial Run Until activation. Returning to Pause should allow focus recovery when Pause becomes unavailable at worker delivery. A focus move that lasts through delivery, as with Library, should continue to be respected. [AT-SPI observations](at-spi.txt)

## Cleanup

I closed the test client without saving. I restored workspace 2, the original active window and the starting pointer position (409, 1307). The four preexisting windows matched their original positions, sizes, workspaces, and floating states. AT-SPI and toolkit accessibility were enabled before and after testing, and the screen-reader preference stayed off.
