# Native Wayland UX review: XYZ → route

**Decision: not accepted for visual UX yet.** The keyboard workflow and geometry result are correct and fully described through AT-SPI, but the numeric result is absent from the rendered inspector at both tested sizes. Its accessibility bounds overlap measurement controls at 1256×756, and scrolling did not make it visible at 1000×700. This is a release-blocking presentation issue for this workflow.

## Build and environment

Reviewed on 2026-12-09 in Hyprland on native Wayland (`WAYLAND_DISPLAY=wayland-1`, HDMI-A-1 3840×2160, scale 1). The application reported `xwayland=false`.

Source hashes matched the requested guard before launch and again after review:

| File | SHA-256 |
|---|---|
| `crates/geometry/src/lib.rs` | `3a2224e74d14cd24cec76bba48d22cbf6a4fd3609a4d9857a37ce24327c28c1e` |
| `prototypes/workbench-ui/src/main.rs` | `e3bd5134cd31f2988b76464a4e1ed451905b43d95f31012f29a1d8c22cdc4f9c` |

Build command, from `/home/nick/dev/fluxion`:

```sh
mkdir -p /home/nick/dev/fluxion/target/workbench-ui/tmp
CARGO_TARGET_DIR=/home/nick/dev/fluxion/target/workbench-ui \
TMPDIR=/home/nick/dev/fluxion/target/workbench-ui/tmp \
cargo +1.97.1 build --release --manifest-path prototypes/workbench-ui/Cargo.toml
```

The release build succeeded in about 31 seconds. It used `rustc 1.97.1 (8bab26f4f 2026-07-14)`. The launched executable was `/home/nick/dev/fluxion/target/workbench-ui/release/electrocad-workbench-prototype`, SHA-256 `ca12c96ba9a30c19abeef8308af078944a7a7afe87567b92b9edf03ff433766b` (43,092,632 bytes). The app ran as PID 1153981, window `0x55a675d0ffd0`.

The V5 fixture was opened by typing this path in the Workbench path field and pressing Return, without opening the file picker or portal:

`/home/nick/dev/fluxion/docs/ux-evidence/fresh-workbench-ux-critic-round55/fixture-all-anchors-v5.json`

The loaded title was `ElectroCAD - Disposable route endpoint separation review fixture`.

## Workflow and geometry result

The one-hour run completed at simulation time 3600.000 s in roughly 0.36 seconds. In Design, I selected `Outbound wire: Cu · AWG 12 · 3.00 m`, cycled the measurement target to `XYZ → route`, focused X, entered `0.4`, then used Tab to focus and enter Y=`0.3`, Z=`2.5`, Tab to the Measure button, and Return to activate it. The route is `(0,0,0) → (0,0,2) → (1,0,2)` m.

The expected nearest point is `(0.4,0,2)` m, distance `sqrt(0.34) = 0.583095189…` m, zero-based segment index `1`, segment fraction `0.4`, and route station `2.4` m. The AT-SPI result node, `XYZ query to Outbound saved route centerline`, reported:

> Full-precision f64 SI values: query XYZ = `(4.0000000000000002e-1, 2.9999999999999999e-1, 2.5000000000000000e0)` m; nearest saved Outbound centerline point = `(4.0000000000000002e-1, 0.0000000000000000e0, 2.0000000000000000e0)` m; distance to centerline = `5.8309518948452999e-1` m; zero-based segment index = `1`; segment fraction = `4.0000000000000002e-1`; route station = `2.3999999999999999e0` m. The description also says this is ideal saved-centerline distance and does not report conductor surface clearance, physical contact, or electrical connectivity.

Keyboard focus advanced X → Y → Z → Measure as expected. Editing X from `0.4` to `0.41` cleared the old result; Return recomputed it. Selecting Return cleared the Outbound result; measuring against Return produced a different result. Changing mode away from XYZ → route cleared it. This confirms stale output invalidation for query, source route, and mode changes.

## Visual and accessibility findings

The same query was checked with the native window at **1000×700** and **1256×756**. At both sizes, the visible inspector showed the selected Outbound route, `XYZ → route`, the three query values, Measure, and the centerline caveat, but no nearest point, distance, segment, fraction, or station. The AT-SPI status node existed, so the computation and accessible description were present while sighted users had no visible result.

At 1256×756, AT-SPI `Component.GetExtents` returned these bounds (in logical window coordinates):

| Element | Bounds `(x, y, width, height)` |
|---|---:|
| Result status `XYZ query to Outbound saved route centerline` | `(977, 227, 256, 92)` |
| Target mode button | `(1151, 222, 82, 21)` |
| X field | `(977, 270, 83, 29)` |
| Y field | `(1064, 270, 82, 29)` |
| Z field | `(1150, 270, 83, 29)` |
| Measure button | `(1165, 303, 68, 29)` |

The result bounds intersect the target-mode and XYZ controls. At 1000×700, the result node initially reported `(797, 474, 184, 146)`, below the inspector’s visible content. I activated the Properties-down action seven times; its reported y coordinate moved to 64, but the captured screen still showed no numeric measurement. Resizing between the two tested sizes and inspector scrolling did not reveal the result.

Screenshots show the missing visible result in both Viewport and Results views and at both sizes:

- [Viewport, 1000×700](wayland/viewport-1000x700.png) — SHA-256 `d98bc469e90273d39f4a890c96e99bf41ed1ddee3743032a47562300d7ce0830`
- [Viewport after inspector scroll, 1000×700](wayland/viewport-1000x700-after-scroll.png) — SHA-256 `ac57f0aba40a0098338e4e300742e8a3fab00446840bfc165f50da724a0d4504`
- [Results, 1000×700](wayland/results-after-measure-1000x700.png) — SHA-256 `03c5687119b7eb0a9a88ff43a1698c09ceaa074beb0e9657f78c3c0029de2325`
- [Viewport, 1256×756](wayland/viewport-1256x756.png) — SHA-256 `3d6bfaf42119733c877fcba84a97a43ec57497166af4d62edf4bd22826658a65`
- [Results, 1256×756](wayland/results-after-measure-1256x756.png) — SHA-256 `789f05c3d6194ee98fbb607dcc056a0455bc22e4251d6f1cdc3c8cfae3b2e848`

## Run and energy invariance

The one-hour run remained `RUN #1`, complete at 3600.000 s. The selected report remained sample 3600 of 3600; the Results view reported 3600 reports before and after measurement. The project title/path and saved geometry were unchanged. The following ledger rows were identical before and after the view-only measurements:

| Energy ledger row | Before and after |
|---|---:|
| Battery chemical decrease | `343995.8797371008 J` |
| Battery internal-resistance heat | `1141.3306836044464 J` |
| Battery polarization-resistor heat | `0 J` |
| Polarization-capacitor stored-energy change | `0 J` |
| Load energy | `342399.2050813232 J` |
| Wire stored-heat change · aggregate | `22.221202244263974 J` |
| Net wire-to-ambient convection · aggregate | `433.1227699198868 J` |
| Numerical residual | `0.000000008961194453149801 J` |

No Save action was used. The query remained view-only and did not change run identity, report count, or ledger values.

## Accessibility and interaction limits

AT-SPI was initially disabled. I enabled `org.a11y.Status.IsEnabled` for tree/name/description/focus inspection, then restored it to `false`. Focused keyboard entry and Tab/Return were exercised. The EditableText interface was not exposed for the direct-path field, so input used Hyprland keyboard shortcut injection. AT-SPI emitted repeated `AddAccessible with unknown signature (so)(so)(so)iiassusau` warnings, but the result node and its description remained queryable.

I did not use a spoken screen reader and make no claim about speech or live announcement. No physical pointer was used. Synthesized pointer attempts on the hierarchy did not change selection, so route selection was completed through the accessible hierarchy action; pointer selection remains unverified.

## UX follow-ups

1. **Blocking:** place the result in a visible, non-overlapping inspector region at both tested sizes and in both Viewport and Results views. Keep the distance, nearest point, segment, fraction, station, and ideal-centerline caveat together. Add screenshot acceptance coverage at 1000×700 and 1256×756.
2. **Segment convention:** source formatting uses `Segment {index}`, while the API and AT-SPI explain that the index is zero-based and adjacent route copy uses one-based segment numbering (`Segment 1 from P1 to P2`). Make the visible result explicit, such as `Zero-based segment index: 1`, or use a one-based segment number with the total count.
3. **Point versus distance:** the exact detail provides a rounded `f64` nearest-point coordinate and an independently computed distance to the ideal centerline. It does not explain that recomputing distance from the rounded point can differ at extreme scales. Add a concise note to the exact detail/help when the result is made visible. The ordinary fixture case did not expose a numerical discrepancy.

No implementation or backlog files were changed in this review.
