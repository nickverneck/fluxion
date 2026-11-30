# Round 36 independent UX retest — focused material radio after resize

Date: 2026-11-30

## Result

The round-35 clipping scenario passed after the round-36 change. On the same
native Wayland client, Copper was keyboard-focused and fully visible at
1000×700. With no input between captures, I resized the client to 1256×756;
Copper remained focused and its full outline stayed inside the inspector.
The reverse resize kept the radio visible, and a repeated 1000×700 to
1256×756 cycle showed no additional inspector scroll jump. The selected wire
remained Outbound and the selected material returned to Copper.

## Method and evidence

The app ran on Hyprland 0.57.2 at scale 1 as a native Wayland client
(`xwayland=false`) and was the only client on workspace 3. I focused Copper
with a pointer click, sent Right then Left to confirm keyboard focus and
return the selection to Copper, and then resized the same floating client
without further input. Client sizes reported by Hyprland were 1000×700 and
1256×756. Workspaces 1 and 2 were preserved; no project was saved and no
simulation action was activated.

- [Keyboard-focused Copper before resizing, 1000×700](ux-evidence/workbench-round36/13-copper-keyboard-focused-1000x700.png)
- [Same focused Copper after resizing, 1256×756](ux-evidence/workbench-round36/14-copper-keyboard-focused-after-resize-1256x756.png)
- [Repeated cycle at 1000×700](ux-evidence/workbench-round36/15-copper-repeat-start-1000x700.png)
- [Repeated cycle at 1256×756](ux-evidence/workbench-round36/16-copper-repeat-end-1256x756.png)

## Limits

This pass validates one focused material radio through a native Wayland
resize at scale 1. It does not cover X11, high-DPI transitions, other
inspector controls, or screen-reader speech/actions. I did not inspect the
Single Step description through AT-SPI or a screen reader.
