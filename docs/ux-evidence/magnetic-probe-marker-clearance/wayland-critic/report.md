# Fresh native Wayland UX critique — magnetic probe notice clearance

## Scope and reviewed build

This was a read-only UX review of P2 #63 at the exact source hashes recorded by the implementation review:

- `prototypes/workbench-ui/src/main.rs`: `351696bd216aaea6e7923faa4618917f1eb1a4f576dcf4444f3afaadd800f15a`
- `prototypes/workbench-ui/src/viewport.rs`: `19c2a7a7429aa21a714b9fafe64f870ff72c62a588a755355b36c404c32057c8`
- Workbench binary: `target/workbench-ui/debug/electrocad-workbench-prototype`, SHA-256 `8f20d80ed96395cf829470753009b28771cf0eb93c32318c70607f68170b8583`

The two disposable V5 fixture hashes and the source/build hashes are in [fixture-hashes.txt](fixture-hashes.txt). No source files were edited and no commit was made.

## Native environment and input method

Workbench ran as a native Wayland client (`xwayland=false`) under Hyprland on `wayland-1`. The active HDMI-A-1 display reported 3840×2160 at scale 1. I tested app window sizes 1000×700 and 1256×756. Before/after desktop state is recorded in [environment-before.json](environment-before.json) and [environment-after.json](environment-after.json).

AT-SPI captured the accessibility tree and activated named controls. Marker and chip-area clicks used synthetic evdev `uinput` events dispatched through Hyprland at the logged coordinates; these are native compositor pointer-dispatch checks, not physical mouse input. The input log retains event order, target names, and coordinates while omitting unrelated window titles and process identifiers.

## Findings

| Check | Native result | Evidence |
|---|---|---|
| Dense four-terminal +Z, 1000×700 | The no-fit state showed no viewport notice chip. Results showed the full explanation, and its AT-SPI status name contained the same explanation. | [viewport screenshot](dense-no-fit-plus-z-1000x700.png), [Results screenshot](dense-results-probe-visible-1000x700.png), [Results AT-SPI snapshot](dense-results-probe-visible-1000x700.json) |
| Dense marker picking, 1000×700 | All four visible terminal markers selected the matching authored IDs: BatteryPositive, BatteryNegative, LoadA, and LoadB. | `dense-pick-{positive,negative,load-a,load-b}-1000x700.json`; BatteryPositive screenshot: [dense-pick-positive-1000x700.png](dense-pick-positive-1000x700.png) |
| Dense +Z, 1256×756 | A safe viewport chip was visible. This differs from the TestPlatform no-fit setup, whose fixed synthetic canvas bounds are 620×500 at both nominal window sizes. BatteryPositive was clicked and selected at this size; the other three dense markers were not separately clicked here. | [correctly labeled screenshot](dense-safe-chip-plus-z-1256x756.png), [snapshot](dense-safe-chip-plus-z-1256x756.json), [pick snapshot](dense-pick-positive-1256x756.json) |
| Sparse single-marker, 1256×756 | After a small camera pan, the chip moved from its initial upper-left position to a new upper position while BatteryPositive moved nearer. The symbol remained pickable and selected Battery with its location editor. This demonstrates native relocation near a marker, but the marker did **not** intersect the old chip rectangle in this capture. | [before](sparse-after-run-plus-z-initial-1256x756.png), [after pan](sparse-pan-small-1256x756.png), [marker pick](sparse-marker-pick-relocated-1256x756.json) |
| Sparse marker picking, 1000×700 | BatteryPositive selected Battery and focused its X-coordinate editor. | [pick snapshot](sparse-marker-pick-relocated-1000x700.json) |
| Click through chip, 1000×700 | A synthetic click in the relocated chip’s blank area, at a point where the Return route passes behind it, reached the viewport and selected Return wire P1/3. This is positive native pass-through evidence. | [post-click screenshot](sparse-chip-route-click-through-1000x700.png), [AT-SPI snapshot](sparse-chip-route-click-through-1000x700.json) |
| Blank chip click, 1256×756 | Inconclusive: the inspector remained displayed but lost focus, so I do not count this as click-through evidence. | `sparse-chip-click-through-relocated-1256x756.json` |

The dense 1000×700 +Z Results snapshot names the complete reason: “Field unavailable at this probe: the nonzero-current finite-segment field is singular on the segment. No zero value is substituted.” The viewport no-fit capture likewise kept the probe glyph absent.

Native true-overlap was **not** demonstrated. In the final short attempt at 1000×700, a small synthetic middle drag did not visibly move the camera or marker; its before/after captures are `sparse-plus-z-overlap-attempt-before-pan-1000x700.png` and `sparse-plus-z-overlap-attempt-after-pan-1000x700.png`. I stopped without claiming an intersection. The implementation’s TestPlatform regression test separately reports a true BatteryPositive-diamond intersection with the prior chip rectangle, relocation, ID picking, and state invariance; that is source/TestPlatform evidence, not native dispatch evidence. TestPlatform does not initialize wgpu.

## State and energy observations

The sparse run completed at simulation time 3600 s (Run #2). It remained complete at the end of pointer checks, with selected sample 3600, current 1.991 A, terminal voltage 47.841 V, SOC 90.05%, both wire temperatures 25.33 °C, and energy residual `8.961194e-9 J`. The Results snapshot records the energy ledger: battery chemical decrease 343995.8797371008 J; battery internal-resistance heat 1141.3306836044464 J; load energy 342399.2050813232 J; wire stored heat 22.221202244263974 J; net wire-to-ambient convection 433.1227699198868 J. Notice presentation and pointer picks did not rerun or edit the project. Camera pose was intentionally changed between view checks; it remained fixed across the marker and chip-area clicks. The click changed selection to the object under the chip, as expected. See [ledger snapshot](sparse-results-ledger-after-picks-1000x700.json).

## UX follow-up

Make the TestPlatform canvas bounds match the actual viewport bounds for each tested window size, or explicitly parameterize and label the smaller synthetic canvas. At 1256×756, native layout found a safe chip slot in the dense +Z view, whereas the current fixed 620×500 TestPlatform case reports no fit. Keep the 1000×700 dense no-fit/Results assertion. Add one compositor-level test fixture or documented native test that positions BatteryPositive so its rendered diamond truly intersects the previous chip rectangle, then verifies relocation, blank-area click-through, Battery selection/focus, and unchanged run/ledger/sample state. Until that native overlap is captured, treat the actual-overlap UX claim as TestPlatform-only.

## Cleanup and evidence integrity

The Workbench and portal were closed. Final verification showed workspace 4 active, cursor at (3839,1080), AT-SPI disabled as before, toolkit accessibility false, screen reader false, and no Workbench or portal client. The original clients remained on their prior workspaces. The disposable V5 fixture files were removed from `/tmp` after their hashes were saved. The checksum manifest covers all retained files in this directory; `sha256sum -c SHA256SUMS` passed after finalization.
