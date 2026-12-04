# Chart tick labels: native Wayland review

## Setup and result

I launched a fresh workbench on Hyprland 0.57.2 using native Wayland at scale 1. The built-in project was edited in memory to use a 12 Ω load, then Run Until completed at 3.000 s. The Results view showed three retained reports over 1–3 s.

At both 1000×700 and 1256×756, the Wire temp chart displayed the same three Y ticks: **25.007**, **25.015**, and **25.023 °C**. They are distinguishable, legible at the compact chart size, and neither clip nor overlap the plot or neighboring labels. The chart keeps enough width for the plotted curves at both window sizes. The outbound and return traces remain coincident, with their solid and dashed series styling visible.

- [1000×700 Results](05-results-1000x700.png)
- [1256×756 Results](07-results-top-1256x756.png)

The exact-data disclosure reported three samples and the data range `25.006628987945888–25.022681073795944 °C`; the rendered curve uses the retained report samples. The final sample remained `3.9665311265546572 A`, `47.682677509875624 V` battery terminal, and `25.02195143353003 °C` for each conductor, matching the existing 12 Ω/3 s reference capture. The [run log](setup-and-run-1000.log), [data disclosure](wiretemp-details-1256.log), and [final sample](results-inspection.log) preserve the text evidence.

## Follow-up recommendation

The chart header still rounds the padded Y range to two decimals (`25.01–25.02 °C`) while the outer grid ticks are now `25.007` and `25.023 °C`. This does not prevent users from distinguishing the ticks, so the duplicate-tick task can close. It does make the summary appear not to match the visible end ticks. Add a follow-up to format the range summary with enough precision to agree with those labels.

## Desktop restoration

The review used temporary workspace 3 and closed the unsaved workbench after capture. Workspace 2 was restored as active; workspaces 1 and 2 and their Chrome windows remain present, and the cursor is back at its original `(409, 1307)` position. No project was saved.
