# Round 35 independent UX critique — focused wire material radio after resize

Date: 2026-11-30

## Result

The focused-radio resize defect reproduced. At a 1000×700 client size, I focused Copper in the selected Outbound wire's material radio group and captured its complete focus outline. I resized the same client to 1256×756 without sending another key or changing selection. Copper remained focused, but the radio row moved against the inspector's top clipping edge and most of its focus outline/content was clipped. Left/Right navigation had been verified in the prior round, but this state shows the focus target is not fully visible after resize. Backlog item 35 remains open; this pass confirms the existing issue rather than implementing a fix.

## Method and evidence

The prototype ran as a native Wayland client on Hyprland 0.57.2 at scale 1. The test client was the only client on workspace 3; workspaces 1 and 2 were preserved. I used individual evdev/uinput keyboard events, selected Outbound, focused Copper, and resized the same floating client. Hyprland reported client sizes of 1000×700 and 1256×756. No project was saved and no simulation action was activated.

- [Copper focused at 1000×700](ux-evidence/workbench-round35/01-copper-focused-1000x700.png)
- [Same focused Copper after resizing to 1256×756](ux-evidence/workbench-round35/02-copper-focused-after-resize-1256x756.png)

## Single Step copy

I did not independently inspect the target-complete accessible description in the live app or command palette. The visible label does not expose that description, and this pass did not use AT-SPI inspection or a screen reader. The implementation report and code review should remain the evidence for that copy until a tree or speech check is recorded.

## Limits

This is one native Wayland client and one Copper control. It does not establish behavior on X11, at high DPI, or with a screen reader. It does not assess physics or numerical behavior.
