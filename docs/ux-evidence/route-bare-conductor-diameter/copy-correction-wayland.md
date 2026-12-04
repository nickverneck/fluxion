# Geometry-copy correction: native Wayland retest

## Result

The updated copy removes the diameter contradiction at both target sizes. The V2 route viewport badge says **METRIC ROUTE CENTERLINES / NO COMPONENT POSES, TERMINAL LOCATIONS, OR CONDUCTOR SOLIDS**. The selected-wire inspector derives a nominal bare-conductor diameter from AWG and says insulation is excluded. The route-length summary says component placement, terminal locations, and conductor solids are not modeled.

One compact-layout follow-up remains: at 1000×700, the selected-wire scope caption wraps below the inspector viewport. Its visible text ends at “viewport shows centerlines”; the rest is clipped. The complete viewport badge remains visible and communicates the route-only geometry limits, so no conflicting diameter claim remains visible. A scoped follow-up was added under backlog item 8.

## Method

I launched the rebuilt Workbench (`prototypes/workbench-ui/target/debug/electrocad-workbench-prototype`, built 2026-12-04 15:09 local) as PID 25875 on native Hyprland Wayland 0.57.2, with `xwayland=false`, HDMI-A-1 at scale 1. The floating client was checked at 1256×756 and 1000×700.

The source route fixture was V3, so I made a disposable V2 conversion for the test: kept the named roles and SI route points, removed V3 instance IDs, moved the load value to the V2 `load_resistance_ohm` field, and set `schema_version` to 2. Its SHA-256 is in [fixture-v2-sha256-before.txt](live-wayland-copy-correction-2026-12-04/fixture-v2-sha256-before.txt). The app opened it as `diametercopyv2`. I did not simulate or save.

The snapshots use AT-SPI plus Hyprland-injected pointer and key events. No physical mouse or keyboard and no spoken screen-reader output were used.

## 1256×756

The [selected Outbound capture](live-wayland-copy-correction-2026-12-04/outbound-selected-wide.png) shows the complete viewport badge and selected-wire caption together. The visible caption ends with “viewport shows centerlines only; component/terminal poses and conductor solids are not rendered.”

The [diameter and route-summary capture](live-wayland-copy-correction-2026-12-04/diameter-summary-wide-final.png) shows **Bare conductor diameter: ≈2.05253 mm**, **Nominal AWG 12; insulation excluded**, and the derived route-length summary beginning **Route centerline: 69 segments, ≈17.934 m**. The complete route-summary description is present in the [AT-SPI snapshot](live-wayland-copy-correction-2026-12-04/diameter-summary-wide-final.json).

## 1000×700

The [top-of-inspector capture](live-wayland-copy-correction-2026-12-04/selected-compact-top.png) shows the complete three-line viewport badge. The selected-wire caption is clipped at the inspector bottom after “viewport shows centerlines”; the full limitation text remains in the wide capture and the compact viewport badge.

After scrolling Properties, the [diameter capture](live-wayland-copy-correction-2026-12-04/diameter-visible-compact-plus-one.png) shows **≈2.05253 mm** and the complete **Nominal AWG 12; insulation excluded** note. The [AT-SPI snapshot](live-wayland-copy-correction-2026-12-04/diameter-visible-compact-plus-one.json) exposes the panel as non-focusable with the exact name `Outbound wire bare conductor diameter: 2.0525253884939479e-3 m` and the full AWG-equation/round-trip description.

For the Tab check, I focused **Apply Outbound wire conductor size** and sent one Tab. The [post-Tab capture and tree](live-wayland-copy-correction-2026-12-04/tab-after-awg-apply-compact.png) show focus on **Outbound wire initial temperature in °C**; the diameter panel remained `focusable=false` in the [snapshot](live-wayland-copy-correction-2026-12-04/tab-after-awg-apply-compact.json).

## Cleanup and limits

The Workbench closed without saving. The temporary V2 fixture and root-level relative-path symlink were removed. Workspace 2 is active, the original Ghostty is the only remaining client, the cursor is `(1920, 1080)`, toolkit accessibility is `true`, screen-reader preference is `false`, and AT-SPI `IsEnabled` is restored to `false`; see [environment-before.json](live-wayland-copy-correction-2026-12-04/environment-before.json) and [environment-after.json](live-wayland-copy-correction-2026-12-04/environment-after.json).

This review checks copy, the derived AWG12 inspector value, its accessibility node, and Tab neutrality. It does not validate a conductor solid, insulation geometry, screen-reader speech, physical input, high-DPI scaling, or simulation behavior.

## Follow-up resolution

The compact caption clipping recorded above was fixed by shortening the visible text. The first retest then found its generic container absent from AT-SPI; an explicit Group role fixed the native accessibility exposure. See the [caption implementation](caption-accessibility-group-implementation.md) and [final native retest](caption-accessibility-group-wayland.md).
