# Results chart focus ring retest

**Disposition:** P2 #22 passes this post-fix Wayland acceptance run. The first isolated chart focus and all nine rapid focus changes reached their expected accessible targets within 300 ms. Wayland presentation timestamps and exact border-pixel checks also show the visible Current chart ring in each expected Current frame before the 300 ms deadline.

## Setup

- Native Hyprland Wayland session, 3840×2160 output at 30 Hz, scale 1.
- Freshly rebuilt direct-wgpu workbench process **PID 264906**, `xwayland=false`, on workspace 4. The window was 1256×756 at (100, 100).
- The prior unsaved workbench **PID 259162** remained open on workspace 3 and was not interacted with.
- Built-in 48 V design, 24 Ω load, battery capacity changed in memory to 1000 Ah, and two 2 m copper AWG 12 conductors. The 1 s maximum step ran to 700,000 s in **38.54 s** and produced **Run #1 / 700,000 reports**. The project was not saved.
- The run screenshot is [high-complete-700000-1256x756.png](recheck-2/high-complete-700000-1256x756.png); the run configuration, accessible chart names, and completion state are in [driver.log](recheck-2/driver.log).

## 300 ms focus checks

After focusing the Results view control, the isolated Tab to Current produced its AT-SPI focus event at **136.2 ms**. The focused state was present at the 300 ms poll. The screenshot's compositor presentation timestamp was **262.8 ms** after the key, and the Current chart perimeter contained **994 exact accent-color pixels**.

I then repeated Tab → Shift+Tab → Tab three times, explicitly waiting for Results-view focus to settle before each cycle. All **9/9** expected AT-SPI focus events and states arrived within 300 ms. Event callbacks took **112.5–140.0 ms**. The captured Wayland frames were presented **255.4–273.0 ms** after their keys.

All seven frames where Current was expected (the isolated transition and six rapid-cycle steps) show its cyan ring: the exact `#62d6d0` accent appears in **994 pixels** along the 3 px chart-card perimeter. The three frames where the Results button was expected have zero exact accent pixels on the Current chart perimeter. The chart crop is 232×289 px; the cyan current trace is inside the chart and excluded from the perimeter count. See the [pixel audit](recheck-2/pixel-audit-timestamped.json), [contact sheet](recheck-2/rapid-focus-pixel-contact-sheet.png), and [timestamped driver output](recheck-2/pixel-retest-250ms-ppm-timestamped.log).

For each image, `grim`'s Wayland trace recorded `ext_image_copy_capture_frame_v1.presentation_time(sec_hi, sec_lo, nsec)`. Those compositor frame timestamps, converted to monotonic nanoseconds, are the image-capture times used for the 300 ms check. Some PPM files finished writing after the deadline; the protocol timestamp establishes that their captured frames were presented before it. Per-image protocol traces are stored beside the PPM files. PNG files in the contact sheet folder are lossless conversions of those PPM captures; pixel counts were calculated from the original PPM data.

The settled traversal also passed: Current → Terminal/load → Current. Full-window captures are [settled-current-to-terminal.png](recheck-2/settled-current-to-terminal.png) and [settled-terminal-to-current.png](recheck-2/settled-terminal-to-current.png).

## Limits and cleanup

Input was injected through Hyprland's synthetic shortcut API, and focus was observed through AT-SPI. This does not establish physical-key latency or human-rated accessibility. The focus-style width/cache explanation remains a plausible source hypothesis; this run establishes the user-visible acceptance result, not the cause.

Earlier untimestamped PNG/crop attempts are retained as exploratory files but are not used for the pass decision. The accepted evidence is the frame-timestamped PPM run above. The unsaved test app ran only on workspace 4; workspace 3/PID 259162 remained untouched. At test end AT-SPI `IsEnabled` was false, toolkit accessibility remained true, screen-reader remained false, and workspace 2 was restored.
