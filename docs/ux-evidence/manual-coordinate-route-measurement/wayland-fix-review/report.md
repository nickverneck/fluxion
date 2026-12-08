# Manual XYZ compact caveat fix: native Wayland retest

**Result: passed at 1000×700 and 1256×756.** The compact manual-coordinate result keeps its separation value and contact/connectivity warning visible together after Measure, with no user scroll. No other actionable defect was found in the tested route-measurement modes.

The fresh [source review](../compact-caveat-fix-source-review.md) approved the fix and found no blockers.

## Runtime and fixture

- Hyprland 0.57.2, native Wayland (`WAYLAND_DISPLAY=wayland-1`, `xwayland=false`), scale 1. The current source was rebuilt with Rust 1.97.1; `cargo build` passed.
- Fresh workbench process PID 700015, isolated on workspace 3. The client was tested at 1000×700 and 1256×756.
- Opened [`70-point-outbound-route.json`](../../selected-point-context-wayland-2026-12-01/70-point-outbound-route.json). Its SHA-256 is `883b028e019f33f79d5512c0c291c5f9b7c4949d8a82b3b31183b683c7f58f7c`, matching HEAD. The project was not saved.
- Environment and raw desktop snapshots are in [`environment.txt`](environment.txt), [`desktop-before.txt`](desktop-before.txt), and [`desktop-after.txt`](desktop-after.txt).

## Compact zero-distance check

Selected saved Outbound P1, entered `(0, 0, 0) m`, and activated Measure with the keyboard. At 1000×700, the result card is fully inside the visible Properties pane: “3D separation: 0 m” is followed by “Distance can't prove contact/connectivity.” The warning wraps onto two lines, and both rows remain visible in [`xyz-zero-measured-1000.png`](xyz-zero-measured-1000.png). The card’s AT-SPI bounds are `[797, 409, 184, 56]`, ending at y=465 within the visible pane. I did not use either Properties scroll button after Measure.

The same check at 1256×756 shows both rows together in [`xyz-zero-measured-1256.png`](xyz-zero-measured-1256.png). The result bounds are recorded in [`xyz-zero-measured-1256.json`](xyz-zero-measured-1256.json). Resizing did not require a manual scroll.

The accessibility node retains the full-precision zero distance, exact target coordinates, view-only/not-saved statement, and full contact/connectivity caveat. Its complete description is in [`xyz-zero-measured-1000.json`](xyz-zero-measured-1000.json) and [`state-comparison.json`](state-comparison.json).

## Nonzero and route-mode behavior

- Entered `(3, 4, 12) m` at 1256×756. The visible result says `3D separation: 13 m` and keeps the same warning below it. See [`xyz-13m-measured-1256.png`](xyz-13m-measured-1256.png) and the accessible snapshot [`xyz-13m-measured-1256.json`](xyz-13m-measured-1256.json).
- Switched to **Same route**, measured Outbound P1→P70, and observed the 17.2638 m chord plus 17.934 m centerline path. See [`same-route-p1-p70-1256.png`](same-route-p1-p70-1256.png) and [`same-route-p1-p70.json`](same-route-p1-p70.json).
- Switched to **Other route**, measured Outbound P1→Return P1. It reports 0 m straight-line separation and the physical-contact/connectivity warning, with no centerline path. See [`other-route-p1-1256.png`](other-route-p1-1256.png) and [`other-route-p1.json`](other-route-p1.json).
- Switching modes cleared the preceding result before the next measurement. Coordinate results remain geometric separation only.

## State and interaction limits

The before/after comparison contains 13 semantic project, selection, run, and energy nodes; all are identical. Outbound P1 remains selected, project component/material values are unchanged, run status remains “Project opened · next run starts at t = 0 s,” and simulation/energy metrics remain unavailable with no report sample. See [`state-comparison.json`](state-comparison.json). The fixture hash still matches HEAD.

Hyprland Lua input dispatch delivered keyboard and pointer events; AT-SPI was used to inspect accessible names/descriptions and activate the route/mode controls. The first attempt to type the long fixture path one key at a time lost characters and showed an open-path error. I recovered by pasting the path after confirming the clipboard was empty, then cleared it immediately. Orca was unavailable, so spoken screen-reader output was not tested. The temporary `org.a11y.Status.IsEnabled` setting was restored to false; `toolkit-accessibility` remained false.

## Restoration

The workbench closed without saving. Workspace 2 is active again with the original Chrome client, the cursor is back at `(353, 295)`, the original accessibility flags are restored, the app process is gone, and the temporary workspace disappeared. See [`restoration-checks.txt`](restoration-checks.txt); before/after desktop details and captures are linked above.
