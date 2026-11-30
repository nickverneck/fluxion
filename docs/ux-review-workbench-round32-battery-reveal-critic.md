# Independent Battery focus reveal review — round 32

Date: 2026-11-30

## Result

The Battery focus reveal passes independent native Wayland review at 1000×700
and 1256×756. I found no remaining actionable focus visibility or scrolling
issue for backlog item 34.

I built the current prototype with `CARGO_TARGET_DIR=target/workbench-ui`, as
required by `prototypes/workbench-ui/run.sh`, and exercised it under Hyprland
0.57.2 at scale 1. The floating test client ran only on workspace 3. Real
`wtype` Tab and Shift+Tab events were sent individually; I waited 0.8 s before
each stop capture. The visible Battery TreeItem was the starting anchor.

At 1000×700, focus stops 19–24 were resistance Apply, nominal voltage input,
nominal voltage Apply, cutoff input, cutoff Apply, and Project Name. Each
focused control, including its full focus border, was visible. Focusing the
nominal input revealed the lower row; moving to its Apply button did not cause
another scroll. The cutoff input and Apply row were also fully visible as focus
moved through them. Reverse traversal from Project Name restored stops 23–19
in order, with the preceding control visible at each step.

At 1256×756, all Battery controls already fit in the inspector. Stops 19–24
and reverse stops 23–19 showed visible focus outlines without unnecessary
scroll movement. Project Name was visible immediately after the Battery
controls.

Tab traversal did not apply a draft or activate a model action: the field
values remained at their defaults, and `Run #` stayed blank. At the wide size,
31 Tabs from the focused Battery TreeItem returned to Battery, the 32nd reached
Outbound, and 31 Shift+Tabs from a focused Battery TreeItem returned to Battery.
The corresponding Battery-start/end captures were pixel-identical. The client
remained mapped at the captured boundaries.

## Evidence

Screenshots are in [the critic evidence folder](ux-evidence/workbench-round32-battery-reveal-critic/).

- 1000×700: [Battery anchor](ux-evidence/workbench-round32-battery-reveal-critic/00-battery-start-1000x700.png), [stop 19](ux-evidence/workbench-round32-battery-reveal-critic/19-stop-19-1000x700.png), [stop 20](ux-evidence/workbench-round32-battery-reveal-critic/20-stop-20-1000x700.png), [stop 21](ux-evidence/workbench-round32-battery-reveal-critic/21-stop-21-1000x700.png), [stop 22](ux-evidence/workbench-round32-battery-reveal-critic/22-stop-22-1000x700.png), [stop 23](ux-evidence/workbench-round32-battery-reveal-critic/23-stop-23-1000x700.png), and [stop 24](ux-evidence/workbench-round32-battery-reveal-critic/24-stop-24-1000x700.png).
- 1000×700 reverse: [stop 23](ux-evidence/workbench-round32-battery-reveal-critic/23-reverse-stop-23-1000x700.png), [22](ux-evidence/workbench-round32-battery-reveal-critic/22-reverse-stop-22-1000x700.png), [21](ux-evidence/workbench-round32-battery-reveal-critic/21-reverse-stop-21-1000x700.png), [20](ux-evidence/workbench-round32-battery-reveal-critic/20-reverse-stop-20-1000x700.png), and [19](ux-evidence/workbench-round32-battery-reveal-critic/19-reverse-stop-19-1000x700.png).
- 1256×756: [Battery anchor](ux-evidence/workbench-round32-battery-reveal-critic/00-battery-start-1256x756.png), [stop 19](ux-evidence/workbench-round32-battery-reveal-critic/19-stop-19-1256x756.png), [stop 20](ux-evidence/workbench-round32-battery-reveal-critic/20-stop-20-1256x756.png), [stop 21](ux-evidence/workbench-round32-battery-reveal-critic/21-stop-21-1256x756.png), [stop 22](ux-evidence/workbench-round32-battery-reveal-critic/22-stop-22-1256x756.png), [stop 23](ux-evidence/workbench-round32-battery-reveal-critic/23-stop-23-1256x756.png), and [stop 24](ux-evidence/workbench-round32-battery-reveal-critic/24-stop-24-1256x756.png).
- 1256×756 reverse: [stop 23](ux-evidence/workbench-round32-battery-reveal-critic/23-reverse-stop-23-1256x756.png), [22](ux-evidence/workbench-round32-battery-reveal-critic/22-reverse-stop-22-1256x756.png), [21](ux-evidence/workbench-round32-battery-reveal-critic/21-reverse-stop-21-1256x756.png), [20](ux-evidence/workbench-round32-battery-reveal-critic/20-reverse-stop-20-1256x756.png), and [19](ux-evidence/workbench-round32-battery-reveal-critic/19-reverse-stop-19-1256x756.png).
- Wide anchored cycle: [start](ux-evidence/workbench-round32-battery-reveal-critic/30-battery-anchor-1256x756.png), [after 31 Tabs](ux-evidence/workbench-round32-battery-reveal-critic/31-after-31-tabs-battery-1256x756.png), [after 32 Tabs](ux-evidence/workbench-round32-battery-reveal-critic/32-after-32-tabs-outbound-1256x756.png), [Battery after one reverse Tab](ux-evidence/workbench-round32-battery-reveal-critic/33-returned-to-battery-1256x756.png), and [after 31 Shift+Tabs](ux-evidence/workbench-round32-battery-reveal-critic/34-after-31-shift-tabs-battery-1256x756.png).

## Cleanup and limits

I closed only the test client, restored workspace 2, and confirmed the
workspace 1 and 2 clients were still present, including PID 1530. I did not
save a project or use the clipboard. An initial discarded attempt launched an
older binary from the wrong target directory; its captures were moved out of
the evidence folder, and none are referenced above.

This review covers visible keyboard focus at scale 1 with synthetic keyboard
input. It does not cover screen readers, high-DPI transitions, or physical
pointer and trackpad behavior. Those broader accessibility items remain in
P1 #11.
