# Fit scene idempotence — native Wayland UX check, round 48

**Result:** Passed. At both 1000×700 and 1256×756, the actual **Fit scene** button restored the complete pair of routed conductor centerlines from a close P1 inspection. Clicking Fit again from the fitted view produced a byte-identical full-client screenshot at each size.

## Environment

- Hyprland 0.57.2, native Wayland (`xwayland=false`), HDMI-A-1 3840×2160 at 30 Hz, compositor scale 1.
- NVIDIA GeForce RTX 3080.
- Rebuilt binary: `target/workbench-ui/debug/electrocad-workbench-prototype`; SHA-256 is in [hashes.txt](hashes.txt).
- The floating client was positioned at `(100,100)`. Hyprland confirmed logical client sizes 1256×756 and 1000×700 before each sequence. The screenshots are compositor crops at those client dimensions.
- Pointer actions were synthetic through Hyprland Lua virtual-pointer dispatch. No physical mouse or trackpad was used.

## Fixture and state

A temporary, valid V3 project used two distinct 3-point routes, each with a 3 m centerline length. For each route, P1→P2 is 0.1 m and P2→P3 is 2.9 m. This made the selected P1 local inspection visibly tighter than the whole-scene fit. Exact coordinates and the fixture SHA-256 are recorded in [fixture-summary.json](fixture-summary.json). The file lived at `/tmp/electrocad-fit-idempotence-round48.json` and was deleted after the review.

The project stayed marked **SAVED PROJECT**; the inspector showed **Saved · Outbound · P1/3** before and after each camera action. `RUN #—`, `Project opened · next run starts at t = 0 s`, and the blank result tiles remained unchanged. This pass checks preservation of the empty result state; no simulation was run. No design change or save occurred.

## Procedure and observations

At 1256×756, I clicked **Inspect** for saved Outbound P1 at global `(1090,304)`. The target-plane ruler changed to 5 cm, and only the selected point and a small adjacent route portion remained in view; the rest extended beyond the viewport. I then clicked the painted **Fit scene** control at `(828,225)`. Both complete 3 m route centerlines returned, with the ruler at 1 m. I clicked Fit again at the same position after settling. See [local inspection](revised-local-inspect-1256x756.png), [first Fit](revised-fit-first-1256x756.png), and [second Fit](revised-fit-second-1256x756.png).

At 1000×700, the same sequence used **Inspect** at `(942,322)` and **Fit scene** at `(650,225)`. The local ruler showed 10 cm; the routes extended past the viewport. Fit restored both complete routes with a 1 m ruler. See [local inspection](revised-local-inspect-1000x700.png), [first Fit](revised-fit-first-1000x700.png), and [second Fit](revised-fit-second-1000x700.png).

The full-client PNGs from first and repeated Fit are byte-identical at both sizes. Pixel comparison reports zero changed pixels in the whole client and viewport crop. The local→Fit viewport crops differ, confirming that the first action changed the camera framing. Exact hashes and counts are in [pixel-diff-summary.json](pixel-diff-summary.json). The complete synthetic input trace is in [input-log.txt](input-log.txt); the final adjusted-fixture sequence begins at 15:58:49 local time.

## Limits and cleanup

The native UI does not expose the full internal camera state, so this review establishes rendered idempotence through exact screenshot comparison rather than direct `CameraState` equality. It tests the blank results state only, at scale 1, with synthetic pointer input. It does not establish physical input behavior or high-DPI scaling.

The Workbench was closed without saving and the temporary project removed. After cleanup, Hyprland showed only the original Ghostty client on workspace 1; the HDMI-A-1 mode and scale were unchanged, and the cursor was restored to `(158,0)`. Before/after compositor snapshots are retained in this directory.
