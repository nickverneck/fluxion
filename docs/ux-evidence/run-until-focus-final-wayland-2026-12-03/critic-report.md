# Run Until focus recovery on native Wayland

## Result

The final candidate recovers focus when Run Until becomes unavailable. At 1000×700, a 3 s run handed focus to Results; Tab moved to the Current chart and Shift+Tab returned to Results, with visible focus indicators throughout. At 1256×756, focus on Pause survived Tab to Cancel and Shift+Tab back to Pause; target completion then moved focus to Results. A focused Cancel also moved to Results when it became unavailable. An enabled Library tab remained focused across completion.

One traversal edge remains to review: after the 700,000 s wide run, forward Tab from the recovered Results tab stayed on Results, while Shift+Tab moved to the Current chart. On the direct 370,000 s completion, Tab moved to Current, though the following Shift+Tab also stayed there. These cases kept a visible focused control and did not reproduce the original frame-only focus loss. The compact 3 s case traversed in both directions as expected. Forward traversal after large retained histories is recorded here for follow-up; this retest does not claim it passes.

## 1000×700 short run

I used the built-in design, selected Load, applied 12 Ω in memory, entered an absolute target of 3 s, focused Run Until, and activated it with generated Return. On completion at 3.000 s, the Results tab had AT-SPI `Focused` state and a visible focus ring. Tab focused Current; Shift+Tab returned focus to Results. [Before activation](01-compact-run-until-focus.png) · [Results focus](02-compact-complete-results-focus.png) · [Tab](03-compact-complete-tab.png) · [Shift+Tab](04-compact-complete-shift-tab.png)

## 1256×756 active and completion cases

I kept the in-memory 12 Ω load and set battery capacity to 1000 Ah to make the active run long enough for keyboard traversal. Run Until moved focus to Pause. Tab moved to enabled Cancel, and Shift+Tab returned to enabled Pause. Letting the run reach 700,000 s then moved focus to Results, whose focus ring was visible. [Pause handoff](08-return-pause-handoff.png) · [Cancel after Tab](09-return-pause-tab-cancel.png) · [Pause after Shift+Tab](10-return-pause-shift-tab-pause.png) · [Results after completion](11-return-pause-complete-results.png)

In a separate 700,000 s run, I left Cancel focused until the target completed. AT-SPI showed Cancel as focused, focusable, enabled, sensitive, visible, and showing while active. On completion Cancel became unavailable, and Results took visible focus. Tab stayed on Results in this high-sample case; Shift+Tab moved to Current. [Focused Cancel while active](20-cancel-focused-active.png) · [Recovered Results focus](21-cancel-unavailable-completion-focus-recovered.png) · [Tab](22-cancel-completion-tab.png) · [Shift+Tab](23-cancel-completion-shift-tab.png)

For the enabled-control preservation case, I moved focus to Library while the 350,000 s run was active. Library retained focus after completion. A direct 370,000 s run moved focus from Pause to Results. Its Tab moved focus to Current. [Library while active](02-library-active.png) · [Library after completion](03-library-complete-focus-preserved.png) · [Direct Results focus](05-direct-complete-results.png) · [Direct Tab](06-direct-complete-tab-current.png)

The result data comprised up to 700,000 retained one-second reports. After completing that large-history case, a forward Tab from Results remained on Results; an additional Tab had the same result. This may be a wide-layout focus-order boundary or a large-history rendering/timing interaction and needs a separate focused check.

## Environment and cleanup

The app ran natively on Hyprland Wayland at scale 1. I used AT-SPI for focus/value/actions and Hyprland-generated keyboard events; pointer input was not used. Screenshots are unscaled client captures at the stated sizes. AT-SPI emitted cache-signature warnings, but returned the control states and text recorded in [the action log](at-spi-actions.txt) and [the Cancel log](cancel-at-spi.txt).

I closed the app without saving. The original two workspaces and four window geometries match the pre-test snapshot; workspace 2 and its original Chrome window are active. The pointer remained at (409, 1307). Toolkit accessibility remained enabled, and the screen-reader preference remained disabled.
