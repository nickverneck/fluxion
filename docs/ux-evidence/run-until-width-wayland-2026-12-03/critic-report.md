# Run Until target width — native Wayland review, 2026-12-03

## Setup

Ran the current workbench build on native Hyprland 0.57.2 Wayland (`xwayland=false`) on the 3840×2160, scale-1 display. The client was resized to 1000×700 and 1256×756. The AT-SPI session bus started with `IsEnabled=false`; I enabled it before relaunching the workbench and restored it to `false` after closing the app. The GNOME toolkit accessibility setting was `true` before the review and was explicitly restored to `true` at cleanup.

I used AT-SPI Text/Value interfaces to inspect the target and Hyprland synthetic keyboard events (`Ctrl+A`, digit keys, Tab, Return) for editing and activation. These are generated events, not physical keyboard input. I did not save a project or edit design properties.

## Results

- At both client sizes, `1000000000` is visible on one line in the expanded target field (100 px for ten digits). The cyan focus border remains visible. The `Run Until` button, units, and adjacent simulation controls remain readable and do not overlap or wrap. See [1000×700 target](target-state-recheck-1000.png) and [1256×756 target](target-1e9-1256x756.png).
- The normal `3600` draft remains readable at 1256×756. Its field returns to the 84 px minimum width; the rest of the row stays clear. See [1256×756 ordinary target](ordinary-3600-1256x756.png).
- A 29-digit draft (`12345678901234567890123456789`) uses the 216 px cap and displays `1234567890…7890123456789` on one line. AT-SPI Text still returns all 29 digits and Value returns `1.2345678901234568e28`. Ctrl+A replacement remains usable while the excerpt is displayed. See the [settled 1256×756 capture](long-draft-1256x756-settled.png).
- From the focused target, Tab moved focus to `Run Until`. Return started the simulation, and AT-SPI reported `Running asynchronously toward t = 1000000000.000 s` and `Simulation started.` The built-in battery reached its SOC cutoff at `34344.32257497555 s` and retained 34,345 reports in under one second of wall time. The terminal status was `Simulation stopped at a battery cutoff.` See [cutoff results at 1256×756](cutoff-1256x756.png).

The target was accepted, but this was not a Pause/Cancel test: the model reached its normal battery cutoff before Pause could be activated. The run did not wait for or reach `1e9 s`.

## Limits

This review covers scale 1 on this Hyprland session. It does not establish behavior at fractional scaling, with physical input devices, or with audible screen-reader output.
