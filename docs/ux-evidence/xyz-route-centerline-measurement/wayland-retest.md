# Native Wayland retest: XYZ → route result layout

**Decision: numeric result layout passes at both tested sizes and both central views. Overall visual acceptance is partial:** the visible result has the expected values and ideal-centerline caveat, but the rounded-point caveat appears only in the AT-SPI description, not as visible text.

Reviewed on 2026-12-09 in Hyprland on native Wayland. The app reported `xwayland=false` on HDMI-A-1 (3840×2160, scale 1). The fixture was opened by typing its absolute path in the Workbench path field and pressing Return. I did not open the picker or a portal.

## Revision and build

The requested source hashes matched before building:

| File | SHA-256 |
|---|---|
| `crates/geometry/src/lib.rs` | `3a2224e74d14cd24cec76bba48d22cbf6a4fd3609a4d9857a37ce24327c28c1e` |
| `prototypes/workbench-ui/src/main.rs` | `8181f631deaa38bb71effff07a08b07d31a0e485720b287b5f00a517b6ee96f8` |

Built successfully with Rust 1.97.1 (`rustc 1.97.1 (8bab26f4f 2026-07-14)`, `cargo 1.97.1 (c980f4866 2026-06-30)`) using:

```sh
mkdir -p target/workbench-ui/tmp
CARGO_TARGET_DIR=/home/nick/dev/fluxion/target/workbench-ui \
TMPDIR=/home/nick/dev/fluxion/target/workbench-ui/tmp \
cargo +1.97.1 build --release --manifest-path prototypes/workbench-ui/Cargo.toml
```

Executable: `target/workbench-ui/release/electrocad-workbench-prototype`
Executable SHA-256: `b232a8f44dfdbe890a3855a802526ce91bdc21b9768ee92fa11441f1924fecae`

## Measurement and visible result

Loaded fixture: `/home/nick/dev/fluxion/docs/ux-evidence/fresh-workbench-ux-critic-round55/fixture-all-anchors-v5.json`. The selected Outbound route was `(0,0,0) → (0,0,2) → (1,0,2)` m. I cycled from `Same route` to `XYZ → route`, typed X=`0.4`, Y=`0.3`, Z=`2.5`, and pressed Measure using the keyboard. AT-SPI focus advanced X → Y → Z → Measure.

The exact result was:

- Distance to centerline: `0.58309518948452999 m` (`sqrt(0.34)`)
- Nearest point: `(0.4, 0, 2) m`
- Zero-based segment index: `1`
- Segment fraction: `0.4`
- Route station: `2.4 m`

The complete card appeared in the app crop at both sizes, in both **Viewport** and **Results**. Its bounds and the measurement controls remained separate:

| Window/view | Mode | X / Y / Z fields | Measure | Result card |
|---|---:|---:|---:|---:|
| 1000×700, Viewport | `[899,97,82,21]` | `[797,145,59,29]`; `[860,145,58,29]`; `[922,145,59,29]` | `[913,178,68,29]` | `[797,272,184,114]` |
| 1000×700, Results | `[899,97,82,21]` | `[797,145,59,29]`; `[860,145,58,29]`; `[922,145,59,29]` | `[913,178,68,29]` | `[797,272,184,114]` |
| 1256×756, Viewport | `[1151,97,82,21]` | `[977,145,83,29]`; `[1064,145,82,29]`; `[1150,145,83,29]` | `[1165,178,68,29]` | `[977,253,256,98]` |
| 1256×756, Results | `[1151,97,82,21]` | `[977,145,83,29]`; `[1064,145,82,29]`; `[1150,145,83,29]` | `[1163,178,70,31]` | `[977,255,256,98]` |

Bounds are the values returned by AT-SPI `Component.GetExtents`; the coordinates align with the corresponding app-local crops. At each size, the whole result card is below the mode, coordinate, and Measure controls, inside the Properties area, and unobstructed in the crop. Its visible text includes the distance, nearest XYZ, zero-based segment index, fraction, station, and the ideal-centerline / no-surface-clearance-contact-connectivity caveat.

The AT-SPI full-precision description also states: “Nearest point coordinates are rounded to f64 independently of the centerline distance; recomputing distance from the rounded coordinates can differ.” **That rounding note is not visible in the compact card** at either tested size. Sighted users see the ideal-centerline caveat; the rounding caveat is exposed through the accessible description only.

## Screenshots

Each crop was made from a fresh full-output capture using the current Hyprland client rectangle (`at=[100,100]`, requested size) and monitor scale 1. Raw full-output captures are 3840×2160; the corresponding crop and hash are listed beside each raw hash.

| View | App crop (SHA-256) | Raw full output (SHA-256) |
|---|---|---|
| 1256×756 Viewport | [measure-1256-viewport.png](wayland-retest/measure-1256-viewport.png) — `42d077dfd6f635b583aaf5681a7e093f60aa56715e514fba49046accbd70a1ef` | [raw frame](wayland-retest/measure-1256-viewport-raw-full.png) — `3eaf347946333ded05817a136ed42c2c4994792838a45e043c4100f3f0a17035` |
| 1256×756 Results | [measure-1256-results.png](wayland-retest/measure-1256-results.png) — `a9155dd8aeca59d0feddf715d03a801598fe459ee91ae4d75326b9e678f02eee` | [raw frame](wayland-retest/measure-1256-results-raw-full.png) — `c2ef358b1e1aef4802bffcc492bca44b0cefa9f2aef3c610f755e2da3d22a021` |
| 1000×700 Viewport | [measure-1000-viewport.png](wayland-retest/measure-1000-viewport.png) — `588492daedd81df0861c3afb76d181674c706aee77139ee8659a3b13ba81d360` | [raw frame](wayland-retest/measure-1000-viewport-raw-full.png) — `4041e03e4efdd99845c009b7f6232710585bc8fe9f7a5ccc2d9068670fd5b585` |
| 1000×700 Results | [measure-1000-results.png](wayland-retest/measure-1000-results.png) — `833934f867e1ece2defbf31d7addbab4dbd399dc331a2b09cdcd336a2591f4ea` | [raw frame](wayland-retest/measure-1000-results-raw-full.png) — `ed048d40c904369cfcfa37f2faad4be263cb247038e898deaeee5c787453d2ec` |

Supplemental crops: [XYZ scroll-body summary/actions at 1000×700](wayland-retest/xyz-route-scroll-actions-1000-before.png) (`9abf36fe999dad6211d7fc1cb83b628c2e63de7d36d129ec6f1b523be919f206`), [ordinary route mode pinned at 1000×700](wayland-retest/ordinary-mode-pinned-1000.png) (`ea0a53fda11ff2da61d3c2b09af6f6956e7a93fc48654772f2958e276e59f7ed`), and [ordinary route mode pinned at 1256×756](wayland-retest/ordinary-mode-pinned-1256.png) (`b1961253756271dc6d9184dd3ce8d0a4a1921f441c00d7ae044c97135930bdb4`). Per-capture raw/crop hashes and window rectangles are in the adjacent `*-capture.json` files.

## Summary and route actions

With `XYZ → route` active, the saved point summary and Inspect / Point controls were in the scrollable Properties body. At 1256×756, when the result was present, the summary and both actions were visible beneath the complete card. At 1000×700, the result stayed visible while one downward Properties scroll step exposed the Inspect and Point controls; their bounds were `[797,445,90,29]` and `[891,445,90,29]`. At 1000×700 with XYZ mode active and no current result, the scroll-body summary and actions were fully visible at `[797,280,184,107]`, `[797,391,90,29]`, and `[891,391,90,29]`. I activated both actions successfully; Inspect changed only the view, and Point controls moved the inspector to the route-point editor without editing geometry.

After cycling back to ordinary `Same route` mode, the summary/actions were pinned above the measurement controls at both sizes:

| Window | Saved point summary | Inspect | Point controls | Mode |
|---|---:|---:|---:|---:|
| 1000×700 | `[797,97,184,107]` | `[797,208,90,29]` | `[891,208,90,29]` | `[906,241,75,21]` |
| 1256×756 | `[977,97,256,88]` | `[977,189,126,29]` | `[1107,189,126,29]` | `[1158,222,75,21]` |

## Keyboard, invalidation, and run invariance

- The typed query followed keyboard focus X → Y → Z → Measure; Return activated measurement.
- Editing X from `0.4` to `0.41` cleared the prior result. Re-measuring and selecting Return cleared the Outbound result. Measuring Return and then cycling the mode to `Same route` cleared the Return result. Snapshots are `reopened-invalidate-query-atspi.json`, `reopened-invalidate-source-atspi.json`, and `reopened-invalidate-mode-atspi.json`.
- The one-hour run reached `3600.000 s` and retained 3600 reports. `Sample 3600 of 3600 · t = 3600 s`, completion status, opened fixture path, and all eight energy ledger rows were byte-for-byte identical in the saved before-measure and after-measure AT-SPI snapshots. No Save action was used and the fixture remained at the same path.

| Ledger entry | Before and after |
|---|---:|
| Battery chemical decrease | `343995.8797371008 J` |
| Battery internal-resistance heat | `1141.3306836044464 J` |
| Battery polarization-resistor heat | `0 J` |
| Polarization-capacitor stored-energy change | `0 J` |
| Load energy | `342399.2050813232 J` |
| Wire stored heat · aggregate | `22.221202244263974 J` |
| Net wire-to-ambient convection · aggregate | `433.1227699198868 J` |
| Numerical residual | `0.000000008961194453149801 J` |

The first app instance ended after the four measurement captures and before invalidation checks. I relaunched the same release executable, reopened the same fixture through the path field, and completed invalidation and summary/action checks in that second instance. The saved before/after simulation snapshots and four main result captures are from the first instance; invalidation and ordinary-mode snapshots/crops are from the relaunch.

AT-SPI emitted `AddAccessible with unknown signature (so)(so)(so)iiassusau` warnings, but the controls, bounds, focus states, and full result description remained queryable. Baseline `org.a11y.Status.IsEnabled=false` was restored to false after inspection. GNOME `toolkit-accessibility` was also restored to its initially observed false setting. No screen reader was used.

## Acceptance

- **Pass:** correct native Wayland backend, direct-path fixture loading, keyboard workflow, exact result, fully visible/non-overlapping result card at both sizes and both central views, query/source/mode invalidation, summary/action reachability, ordinary-mode pinned layout, and one-hour run/ledger invariance.
- **Partial:** the compact visual card omits the rounded-point-distance caveat; AT-SPI exposes it in the full-precision description.
