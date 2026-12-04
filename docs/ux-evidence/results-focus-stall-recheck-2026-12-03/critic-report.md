# Results focus traversal recheck on native Wayland

## Result

The reported 700,000-report traversal stall did not reproduce when each key transition settled for one second. At 1256×756, after the 700,000 s run completed and I waited two seconds, Tab moved focus from Results to Current, a second Tab moved to Terminal/load, and Shift+Tab returned through Current to Results. A separate run extending the existing history from 700,000 to 700,003 reports passed the first Tab immediately after the completion status appeared.

Focus transitions sent only 0.3 s apart were less reliable in the high-history view: after the first Tab reached Current, a Shift+Tab 0.3 s later left focus on Current, and a following Tab also left it there. After a one-second settle, Shift+Tab reached Results and another Shift+Tab reached Viewport. This points to an input/render timing sensitivity under a large history, but this recheck does not isolate whether the source is GPUI event dispatch, rendering latency, or the synthetic input harness.

A 3 s short-run baseline also passed: an immediate Tab after observing completion moved focus from Results to Current. Therefore the original high-history anomaly is not a persistent inability to traverse; only rapid consecutive traversal remains a candidate timing follow-up.

## Procedure and evidence

The app ran natively on Hyprland Wayland at scale 1 and was floated at 1256×756. I used AT-SPI to focus controls and edit the Load (12 Ω) and battery capacity (1000 Ah) in memory; no project was saved. Hyprland-generated keys activated Run Until and performed traversal.

- [Short-run immediate Tab log](short-immediate-tab.log) and [screenshots](short-immediate-before-run.png), [completion and focus](short-immediate-tab-300ms.png).
- [700,000-report run with two-second completion settle and one-second traversal settles](large-history.log); captures: [completed](large-completed-after-2s-settle.png), [Tab to Current](large-after-tab-1s-settle.png), [Tab to Terminal/load](large-after-second-tab-1s-settle.png), [reverse to Current](large-after-shift-tab-1s-settle.png), [reverse to Results](large-after-second-shift-tab-1s-settle.png).
- [Rapid high-history traversal log](immediate-recovery.log) and [reverse retry after one-second settle](reverse-settle.log).
- AT-SPI warnings are retained in the corresponding `*-warnings.txt` files. AT-SPI states and text were still available.

For the short baseline, I changed capacity back to 20 Ah, which reset the simulation to time zero, then ran to 3 s. I closed the app without saving afterward.

## Cleanup

The app was closed. Workspace 2 is active; the original four windows and geometries match the pre-run snapshot. Pointer position stayed at (409, 1307). Toolkit accessibility stayed enabled and screen-reader preference stayed disabled. See the `*-before.json` and `*-after.json` state snapshots.
