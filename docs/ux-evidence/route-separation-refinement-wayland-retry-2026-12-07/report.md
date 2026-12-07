# Native Wayland route-separation refinement review

**Result: visual review passed at 1000×700 and 1256×756.** The straight-line-distance scope copy, all four saved endpoint values, and the missing-anchor reason were visible in the right Properties inspector while scrolling. This is a focused review of the route-separation refinement, not a full workbench accessibility review.

## Build and environment

- Workbench source commit: `2141032` (`Clarify route endpoint distance status`). Repository HEAD was `89bb9bb`; later commits only changed documentation.
- The existing cached Workbench binary was reused and its hash rechecked before launch: `289f9ecf1af953ef477d4011f31b96619594bed172404bb38aa834eb763a0717`. See [`binary.sha256`](binary.sha256) and [`source-commit.txt`](source-commit.txt).
- Hyprland 0.57.2, native Wayland (`WAYLAND_DISPLAY=wayland-1`); the app environment set `XDG_SESSION_TYPE=wayland` and unset `DISPLAY`. Both client records report `xwayland=false`.
- Each launch used a detached process and a compositor size rule. The first client was 1000×700; it was resized to 1256×756 for the wide pass. Exact client metadata is in [`workbench-1000x700.json`](workbench-1000x700.json) and the screenshot/input log.

## Visible route values and scope

The disposable all-anchor fixture showed the expected endpoint values at both sizes:

| Route | Start | End | 1000×700 evidence | 1256×756 evidence |
|---|---:|---:|---|---|
| Outbound | 13 cm | 0 m | [`outbound-endpoint-start-1000x700.png`](outbound-endpoint-start-1000x700.png), [`outbound-endpoint-end-distance-1000x700.png`](outbound-endpoint-end-distance-1000x700.png) | [`outbound-values-1256x756.png`](outbound-values-1256x756.png) |
| Return | 30 cm | 40 cm | [`return-start-value-1000x700.png`](return-start-value-1000x700.png), [`return-end-value-1000x700.png`](return-end-value-1000x700.png) | [`return-up-2-1256x756.png`](return-up-2-1256x756.png), [`return-end-value-1256x756.png`](return-end-value-1256x756.png) |

The inspector showed “Straight-line distance between a saved route endpoint and its symbolic terminal anchor,” followed by the limits on physical contact, electrical connectivity, current direction, and terminal surfaces. “Zero distance does not imply contact” was also visible. At 1000×700, the opening and initial paragraph portion are in [`outbound-distance-card-1000x700.png`](outbound-distance-card-1000x700.png), and the remainder is shown across adjacent [`outbound-distance-row-1000x700.png`](outbound-distance-row-1000x700.png) and [`outbound-distance-row-next-1000x700.png`](outbound-distance-row-next-1000x700.png) scroll captures. At 1256×756, see [`return-scope-prefix-2-1256x756.png`](return-scope-prefix-2-1256x756.png). The note and endpoint values occupy nearby scroll positions in the same inspector; the caveat tail remains visible beside endpoint cards while scrolling. The actual values stay labelled by endpoint and unit.

The separate missing-anchor fixture showed the inline reason “No saved terminal point” for Outbound start at both sizes: [`missing-anchor-start-1000x700.png`](missing-anchor-start-1000x700.png) and [`missing-anchor-outbound-1256x756.png`](missing-anchor-outbound-1256x756.png). The explanatory scope text remains above the endpoint rows in the same scrollable panel.

At 1000×700 the value rows appear near the lower edge of the narrow right inspector after the scope/attachment content; the Start and End values are visible in successive scroll positions. At 1256×756 the wider/taller inspector shows both values for a route together (`outbound-values-1256x756.png` and `return-up-2-1256x756.png`). The full scope paragraph is one nearby scroll position above the Return rows; its short zero-distance/contact warning remains visible alongside endpoint content during the transition.

## Inspector scrolling and interaction scope

The retry moved the pointer into the Properties panel before emitting virtual high-resolution wheel events: local `(900,400)` at 1000×700 and `(1100,400)` at 1256×756. The scroll visibly changed the right panel from the route-measurement/material section through geometry and terminal-location sections to the symbolic-attachment and distance rows. [`outbound-pointer-over-inspector-1000x700.png`](outbound-pointer-over-inspector-1000x700.png) and [`outbound-wheel-3-over-inspector-1000x700.png`](outbound-wheel-3-over-inspector-1000x700.png) show the compact-size change. Exact input actions are in [`input-log.jsonl`](input-log.jsonl); the helper and wheel scripts are hash-listed in [`scripts.sha256`](scripts.sha256).

The prior attempt had emitted wheel events while the pointer remained over the left Hierarchy panel; this retry deliberately placed it over Properties. The prior status-143 exit cause remains unknown. It did not recur with this detached launch.

No route or property edit, Apply action, Save, or simulation Run was performed. The review opened only the two disposable fixtures, changed the selected hierarchy role, scrolled the inspector, and resized the window.

AT-SPI spoken output and a live accessibility tree were not verified in this retry. The presentation helper and its accessible name/description wiring were reviewed in source and are covered by TestPlatform assertions; those checks do not replace screen-reader verification under P1 #11.

## Desktop restoration

The app was closed through Hyprland, its window disappeared immediately, and the detached process was absent after two seconds. The temporary window rule was disabled, workspace 1 restored, and cursor returned to `(493,491)`. Baseline and post-restoration snapshots are byte-identical for the active workspace/window, client list, monitors, input devices, config errors, cursor, and Hyprland config hash. Only Ghostty remained as a client; the temporary wheel device was gone. See the `baseline-*` and `after-restoration-*` snapshot files and [`close-observed.json`](close-observed.json).

## Recommendation

The native visual check supports closing the route-copy/missing-anchor discoverability refinement in P1 #8. Keep independent screen-reader testing under P1 #11. No additional visual follow-up task was identified in this focused review.
