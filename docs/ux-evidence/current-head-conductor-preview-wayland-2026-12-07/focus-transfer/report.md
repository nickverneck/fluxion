# Field preview focus transfer retest

## Environment and method

- Retested the Workbench on Hyprland 0.57.2, native Wayland (`xwayland=false`), scale 1, at 1000×700 and 1256×756.
- Ran the built-in read-only model to completion at 3600 s with 3600 reports. No project was saved.
- Temporarily enabled toolkit accessibility and AT-SPI for inspection; screen-reader preference stayed false. Closed the exact Workbench PID without saving and restored workspace 2, cursor `(353,295)`, toolkit accessibility false, and AT-SPI `IsEnabled=false`. The original Ghostty and Chrome windows remain; Hyprland configuration hash is unchanged.
- Enter/Space came from a temporary evdev virtual keyboard; pointer clicks were compositor-injected; AT-SPI actions used `/usr/bin/python3` and GI `Atspi`. This does not validate physical input or spoken screen-reader output.

## P2 #55 — passed

At 1256×756, one Tab from the selected Results tab focuses the pinned Field button. Enter and Space then reveal the preview and move visible and AT-SPI focus to the currently selected Outbound radio. Pointer click and AT-SPI Click do the same. At 1000×700, Enter, pointer, and AT-SPI Click transfer focus in the same way. Outbound is exposed as a selected `RadioButton`; Return is unselected. The Field activation itself does not change the selected role.

The full preview remains visible after focus transfer. At 1000×700 the caveat bounds are `[185,376,584,76]`; at 1256×756 they are `[253,374,694,76]`. Both fit inside the Results viewport. On the focused radio, Space leaves the selected role unchanged, Right selects Return, and Left restores Outbound. One Tab from Outbound moves to Project name in the global focus order, with no need to traverse the former 25 intervening stops.

The semantic AT-SPI nodes for the project hierarchy, selected report/time, run completion, final values, and all eight energy-ledger entries match across the Results-top and Field activation snapshots. The run stayed at report 3600 / 3600 s. No project, simulation, or camera controls were edited; camera state is not directly exposed by this accessibility snapshot.

## P3 #56 — clarified, still open

Pointer activation from the Results top updates the position chip to `middle` and enables Up at both sizes. Keyboard Enter/Space and AT-SPI Click reveal the same card and focus the selected radio, but the chip continues to say `top` and Up remains unavailable immediately and after one second without another input. A subsequent radio key event refreshes the chip to `middle` and enables Up. The issue therefore covers keyboard activation as well as AT-SPI activation; the pointer path is the passing control case.

## Evidence

- [Results at 1256×756](results-top-1256.png)
- [Enter focus transfer at 1256×756](enter-focus-1256.png)
- [Space focus transfer at 1256×756](space-focus-1256.png)
- [Pointer focus transfer at both sizes](pointer-focus-1256.png), [1000×700](pointer-focus-1000.png)
- [Enter focus transfer at 1000×700](enter-focus-1000.png)
- [AT-SPI and scroll-state snapshots](critic_driver.py)
- [Retained semantic-state comparison](state-comparison.json)
- [Desktop and accessibility state before/after](before.json), [after.json](after.json)
