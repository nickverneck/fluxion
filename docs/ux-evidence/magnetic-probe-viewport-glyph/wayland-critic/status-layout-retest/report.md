# Magnetic probe status layout: native Wayland retest

**Date:** 2026-12-05 22:53–23:11 America/New_York  
**Result:** P2 #36 passes. With the earlier source and native field-glyph review, P3 #10 also passes. The offset clears the heading at both sizes, the status remains accessible and passive, and no project save was issued.

## Build and run identity

Launched `./prototypes/workbench-ui/run.sh` on native Hyprland Wayland with `/tmp/electrocad-magnetic-probe-review/electrocad.json`. The Workbench reported `xwayland=false`; it ran at `(100,100)` in 1000×700 and 1256×756 windows. The retained fixture hash and current source, binary, lockfile, and manifest hashes are recorded in [`identity-source-fixture.sha256`](identity-source-fixture.sha256); the binary file metadata is in [`binary-stat.txt`](binary-stat.txt).

| Item | Identity |
|---|---|
| Repository HEAD | `6e457926d1273f277ff11ed9c776509863a9d89a` |
| `main.rs` SHA-256 | `e575e8732ac3a8e6d2309afb9866bc412b00851e6eeb1cb9095a7668a06eaad4` |
| `viewport.rs` SHA-256 | `a421e88e869e279f9e0a472e0720dcfadf58316e2720f413ef287016fe69316e` |
| Workbench binary SHA-256 | `2c050aa87aa2a4bf0820ffec26c52f190c23a333b9955463c6441bacf6458112` |
| Fixture SHA-256 | `6031bb648f0e05454fccdb4dc1083a1946d8aea6a78ecb63dd8a739b050477f3` |
| Toolchain / compositor | rustc and cargo 1.97.1; Hyprland 0.57.2 |

## Layout retest

The prior native report recorded status extents `[193,202,360,67]` at 1000×700 and `[261,202,360,67]` at 1256×756. The route badge covered about 13 px of the heading at both sizes. The original screenshots and trees are preserved here as [`prior-overlap-1000.png`](prior-overlap-1000.png), [`prior-overlap-1256.png`](prior-overlap-1256.png), and their JSON snapshots.

The fresh native AT-SPI extents are `[193,226,360,67]` at 1000×700 and `[261,226,360,67]` at 1256×756. In both ready screenshots the status starts below the badge with about 11 px of visible clearance. The complete `OBSERVATION POINT · B DIRECTION` heading and explanatory body are visible. AT-SPI exposes the complete ready name/body: “Magnetic probe viewport: B direction · fixed-length view aid; it does not encode |B|. Results shows |B| in teslas.” See [`viewport-ready-1000.png`](viewport-ready-1000.png) and [`viewport-ready-1256.png`](viewport-ready-1256.png).

The status stays clear of the reference scale: its bounds are `[193,401,229,63]` at compact and `[261,453,229,63]` at wide. The fit/reset controls are above the card at both sizes; the compact camera-control popover in [`camera-controls-1000.png`](camera-controls-1000.png) is also separate from the status.

## Picking and state invariants

At compact, a compositor-injected click at window-local `(400,267)` passed through the status card and selected the Outbound route. The before/after trees show the selected component changing from Battery to Outbound wire while the ready status remains exposed; see [`pre-pick-1000.json`](pre-pick-1000.json), [`post-pick-1000.json`](post-pick-1000.json), and the matching screenshots.

At wide, Return was selected first, then a click at `(515,290)` on its routed centerline underneath the status card selected Outbound. The click lies inside the card bounds `[261,226,360,67]`. The post-pick tree still exposes the same ready status; see [`wide-return-before-hidden-pick.json`](wide-return-before-hidden-pick.json), [`wide-post-hidden-pick-final.json`](wide-post-hidden-pick-final.json), and [`wide-hidden-pick-near-card-bottom.png`](wide-hidden-pick-near-card-bottom.png).

Before and after the overlay and route-picking checks, the Results trees retain the same opened project, completed run at `5.000 s`, selected sample `5 of 5`, `By = +0.000015912902865292606 T`, Outbound Along / Return Against conventional-current choices, energy-ledger description, and residual `-0.000000000000010149867057940298 J`. The before/after trees are [`results-configured-1000.json`](results-configured-1000.json) and [`results-after-passive-overlay-1000.json`](results-after-passive-overlay-1000.json). The viewport framing remains visually fixed across [`pre-pick-1000.png`](pre-pick-1000.png) and [`post-pick-1000.png`](post-pick-1000.png). The project file hash remained unchanged, and no Save action was issued.

## Singular state and sign check

At compact, setting the probe to `(-0.05,0,0) m` produced the accessible singular error and “No magnetic probe glyph is shown.” [`viewport-singular-1000.json`](viewport-singular-1000.json) exposes that complete status at `[193,226,360,86]`. [`viewport-singular-1000.png`](viewport-singular-1000.png) shows the badge and status separated and no stale marker or arrow.

A brief +X camera snap showed the +By glyph pointing screen-up in [`viewport-plus-x-1000.png`](viewport-plus-x-1000.png). The matching configured Results tree records the known positive `By` above. The view aid remains a fixed 0.20 normalized route-display units; magnitude remains in teslas in Results. The analytical model remains steady-current endpoint sampling for ideal zero-radius filaments in vacuum, without inferred terminal connectivity or induction/transient Maxwell effects. Detailed sign reversal, camera orbit, and resize checks remain in the [earlier native review](../report.md); the [source layout review](../../source-review-status-layout.md) and [prior resize source review](../../source-review-resize-fix.md) are also preserved.

## Cleanup and acceptance

The Workbench was closed through Hyprland without saving. The original Ghostty returned to `(22,22)`, 3796×2116, on workspace 1; the cursor returned to `(600,265)`. Monitor, client, workspace, Hyprland option, GNOME accessibility, toolkit-accessibility, screen-reader, and AT-SPI enabled states match their before snapshots. [`environment-comparison.txt`](environment-comparison.txt) records each restored value, and [`input-log.jsonl`](input-log.jsonl) records the review actions. All evidence checksums are in [`SHA256SUMS`](SHA256SUMS).

The offset and passive picking acceptance checks pass at both sizes. Together with the earlier sign/orientation, refresh, singular/no-glyph, model-limit, state-invariance, and resize evidence, this closes P3 #10. The earlier resize capture was about 130 ms after compositor size change; it found no stale glyph/status, but does not rule out a shorter transient paint.
