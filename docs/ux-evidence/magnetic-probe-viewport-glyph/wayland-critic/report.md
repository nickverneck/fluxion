# Magnetic probe viewport glyph: native Wayland review

**Date:** 2026-12-05 21:57–22:35 America/New_York  
**Result:** P3 #10 remains open. The field glyph, sign, coordinate refresh, passive overlay, and controlled resize states behaved as expected. A reproducible status-card heading overlap remains at both requested window sizes, so the visual acceptance check is not fully met.

## Build and run identity

Launched the current Workbench with `./prototypes/workbench-ui/run.sh` under Hyprland native Wayland. The Workbench client reported `xwayland=false`; it was opened at 1000×700 and resized to 1256×756. The retained fixture was `/tmp/electrocad-magnetic-probe-review/electrocad.json`. The review used a 5 s run and did not save the project.

| Item | Identity |
|---|---|
| Repository HEAD | `6e457926d1273f277ff11ed9c776509863a9d89a` |
| `main.rs` SHA-256 | `559525b6cc723c62f6df17092f7440a074fac10e94d31e564de34a53e5711e02` |
| `viewport.rs` SHA-256 | `a421e88e869e279f9e0a472e0720dcfadf58316e2720f413ef287016fe69316e` |
| Workbench manifest SHA-256 | `43d7eb8889b88e73bf00ae03490e246e5c10c78ca6cb5ce0b02b98586ad70b49` |
| `Cargo.lock` SHA-256 | `55da6a5efa08223d748969f04561270cb36bd323b87bc2192b7cf1543ad24a25` |
| Fixture SHA-256 | `6031bb648f0e05454fccdb4dc1083a1946d8aea6a78ecb63dd8a739b050477f3` |
| Workbench binary | `target/workbench-ui/debug/electrocad-workbench-prototype`, 103082568 bytes, mtime `2026-12-05 21:58:10.574675253 -0500` |
| Binary SHA-256 | `6602c7142ef28e43505ba3c8daaa7e89c675a230cbe88ef2db5270db881c6bd7` |
| Toolchain / compositor | rustc and cargo 1.97.1; Hyprland 0.57.2; monitor HDMI-A-1, 3840×2160 at scale 1 |

The exact source, lockfile, fixture, and binary hashes are also recorded in [`identity-source-fixture.sha256`](identity-source-fixture.sha256); supporting command output is in [`binary-stat.txt`](binary-stat.txt), [`rustc.txt`](rustc.txt), [`cargo.txt`](cargo.txt), [`hyprland-version.txt`](hyprland-version.txt), and [`workbench.stdout.log`](workbench.stdout.log).

## Live field and 3D glyph

Loaded the fixture, completed the 5 s run, and used sample 5 of 5 at `t=5 s`. The sample current was `1.9915977 A`. At probe `(0,0,0) m`, with Outbound Along and Return Against, Results reported `By = +0.000015912902865292606 T` (`+1.5912902865292606e−5 T`). Reversing both directions reported the exact opposite, `−0.000015912902865292606 T`. The 3D observation diamond and direction arrow changed sign with the field. Under +X and +Z snaps and after orbiting, the arrow remained aligned to world XYZ (including world +Y), rather than rotating with the camera.

Evidence: [`run-completed-1000.png`](run-completed-1000.png), [`sample-values-1000.png`](sample-values-1000.png), [`results-field-active-1000.png`](results-field-active-1000.png), [`results-field-reversed-1000.png`](results-field-reversed-1000.png), [`viewport-positive-x-1000.png`](viewport-positive-x-1000.png), [`viewport-sign-reversed-1000.png`](viewport-sign-reversed-1000.png), [`viewport-sign-reversed-positive-z-1000.png`](viewport-sign-reversed-positive-z-1000.png), and [`viewport-orbited-sign-reversed-1000.png`](viewport-orbited-sign-reversed-1000.png). The corresponding AT-SPI snapshots are stored alongside the screenshots.

## Refresh, status, and route picking

Changing the probe coordinate and navigating to a different sample refreshed the field result and glyph. Changing current direction refreshed the sign. At the singular point on the Outbound segment (`x=−0.05 m`, `y=z=0`), Results and View showed the explicit no-glyph singular status. The status was exposed to AT-SPI. An outside-framing state was also exercised during the pan/resize checks below.

The ready status is accessibility-exposed as “Magnetic probe viewport: B direction · fixed-length view aid; it does not encode |B|. Results shows |B| in teslas.” The fixed-length and magnitude explanation was visible at both sizes. Clicking a route centerline selected the expected route. A route centerline passing underneath the status card was also selectable at window-local `(400,267)`, confirming the passive card did not intercept picking. Picking changed route selection only; run completion, sample, result, ledger and camera remained unchanged. No save was issued.

**Defect — status heading overlaps route badge (both sizes).** In View at 1000×700 and 1256×756, the route-centerline badge overlaps the top of the status card by approximately 13 px and partially covers `OBSERVATION POINT · B DIRECTION`. The explanatory body remains readable and exposed to accessibility, but the heading is visibly obscured. Reproduction: load the routed fixture, run to 5 s, select sample 5, set `(0,0,0) m`, use View with the default framing. See [`viewport-ready-1000.png`](viewport-ready-1000.png) and [`viewport-ready-1256.png`](viewport-ready-1256.png). This is a reproducible visual defect and an actionable layout follow-up; P3 #10 stays open pending its disposition.

Picking evidence: [`route-centerline-picked-1000.png`](route-centerline-picked-1000.png) and [`route-under-status-card-click-1000.png`](route-under-status-card-click-1000.png). Refresh and singular evidence: [`changed-coordinate-1000.png`](changed-coordinate-1000.png), [`changed-sample-4-1000.png`](changed-sample-4-1000.png), and [`viewport-singular-1000.png`](viewport-singular-1000.png).

## Resize and framing

With camera reset, a single 70 px horizontal pan at 1256×756 established Ready. No camera input was made during the resize pair. On wide→compact (1000×700), both the immediate and 1 s settled snapshots reported OutsideFraming. On compact→wide (1256×756), both reported Ready. Thus the final status follows the available framing in this controlled edge case. A pan60 control remained Ready at both sizes. No stale glyph or status was visible in the immediate screenshots; capture occurred about 130 ms after the compositor reported the new size, so this review cannot rule out a shorter, sub-capture transient paint.

Evidence: [`pan70-wide-to-compact-immediate.png`](pan70-wide-to-compact-immediate.png), [`pan70-wide-to-compact-settled.png`](pan70-wide-to-compact-settled.png), [`pan70-compact-to-wide-immediate.png`](pan70-compact-to-wide-immediate.png), [`pan70-compact-to-wide-settled.png`](pan70-compact-to-wide-settled.png), with status snapshots in matching `.json` files. Pan60 control snapshots are also retained. An earlier +79 px case was OutsideFraming at both compact and wide; it did not establish a wide Ready precondition and is not evidence of a resize status regression.

## Environment and cleanup

Before/after compositor snapshots are in `environment.txt`, `monitors-{before,after}.json`, `clients-{before,after}.json`, `workspaces-{before,after}.json`, and `activeworkspace-{before,after}.json`. After closing Workbench without saving, the original Ghostty client was restored at the same tiled geometry `[22,22]`, size `[3796,2116]`, workspace 1; workspace 1 is active. The cursor was restored to `(600,265)`. `toolkit-accessibility` and `screen-reader-enabled` were false before and after. AT-SPI was disabled after inspection; its before and after values are recorded in the corresponding `atspi-enabled-*.txt` files. Hyprland monitor state is in the before/after monitor snapshots; border, inner/outer gap, and follow-mouse values are in matching `hypr-*-before.json` and `hypr-*-after.json` files and were restored to the same values.

The complete action and timing log is [`input-log.jsonl`](input-log.jsonl). The initial repository state and pre-existing worktree diff are preserved as [`git-status-before.txt`](git-status-before.txt) and [`source-backlog-diff.patch`](source-backlog-diff.patch). This review added evidence/report files only; it did not edit source or backlog, and did not commit or push.

## Acceptance disposition

The nonzero field, reversed sign, world-space direction, refresh behavior, singular state, accessible fixed-length explanation, passive picking behavior, and controlled resize/final framing checks passed. The status heading overlap is reproducible at both requested sizes, so P3 #10 is **not complete** and remains open. The short immediate screenshots found no stale glyph/status after capture, with the stated sub-130 ms limitation.
